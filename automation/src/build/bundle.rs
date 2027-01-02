use super::*;
use serde_json::Map;
use std::os::unix::fs::DirBuilderExt;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) struct Stage {
    parent: PathBuf,
    app: PathBuf,
    dest: PathBuf,
    executable: String,
    plist: Map<String, Value>,
    sealed: bool,
    keep: bool,
}
impl Drop for Stage {
    fn drop(&mut self) {
        if !self.keep {
            let _ = fs::remove_dir_all(&self.parent);
        }
    }
}

fn exclusive(file: &Path) -> Fallible<()> {
    match fs::symlink_metadata(file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        _ => Err("destination collision".into()),
    }
}
impl Stage {
    fn resources(&self) -> PathBuf {
        self.app.join("Contents/Resources")
    }
    fn open(&self) -> Fallible<()> {
        need(!self.sealed, "bundle already sealed")
    }
    fn reserved(&self, file: &str) -> Fallible<PathBuf> {
        self.open()?;
        leaf(file)?;
        let p = self.resources().join(file);
        exclusive(&p)?;
        Ok(p)
    }
}
impl Build {
    fn stage(&self) -> Fallible<&Stage> {
        self.bundle.as_ref().ok_or_else(|| "no bundle".into())
    }
    pub fn begin(&mut self, name: &str) -> Fallible<()> {
        need(self.bundle.is_none(), "only one bundle may be built")?;
        leaf(name)?;
        let binary = self.binary.as_ref().ok_or("no validated executable")?;
        let executable = binary.file_name().unwrap().to_string_lossy().to_string();
        let parent = self.output.join(format!(
            ".rustic-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_err(io)?
                .as_nanos()
        ));
        let app = parent.join(format!("{name}.app"));
        let dest = self.output.join(format!("{name}.app"));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&parent)
            .map_err(io)?;
        let stage = Stage {
            parent,
            app,
            dest,
            executable,
            plist: Map::new(),
            sealed: false,
            keep: false,
        };
        let mac = stage.app.join("Contents/MacOS");
        fs::create_dir_all(&mac).map_err(io)?;
        fs::create_dir(stage.resources()).map_err(io)?;
        fs::copy(binary, mac.join(&stage.executable)).map_err(io)?;
        self.bundle = Some(stage);
        Ok(())
    }
    pub fn property(&mut self, key: &str, v: Value) -> Fallible<()> {
        self.stage()?.open()?;
        let stage = self.bundle.as_mut().unwrap();
        leaf(key)?;
        need(
            stage.plist.len() < 64 && stage.plist.insert(key.into(), v).is_none(),
            "duplicate or excessive plist key",
        )
    }
    pub fn field(&mut self, key: &str, value: &str) -> Fallible<()> {
        self.stage()?.open()?;
        leaf(key)?;
        let info = self
            .info
            .as_mut()
            .and_then(Value::as_object_mut)
            .ok_or("missing release info")?;
        need(
            info.len() < 128 && !info.contains_key(key),
            "duplicate build metadata",
        )?;
        info.insert(key.into(), Value::String(value.into()));
        Ok(())
    }
    pub fn copy(&mut self, source: &str, dest: &str) -> Fallible<()> {
        let file = self.resource(source)?;
        let target = self.stage()?.reserved(dest)?;
        fs::copy(file, target).map_err(io)?;
        Ok(())
    }
    pub fn icon(&mut self, source: &str, dest: &str) -> Fallible<()> {
        need(
            source.ends_with(".png") && dest.ends_with(".icns"),
            "expected PNG and ICNS",
        )?;
        let src = self.resource(source)?;
        let file = self.stage()?.reserved(dest)?;
        let set = self.stage()?.parent.join("App.iconset");
        fs::create_dir(&set).map_err(io)?;
        for size in [16, 32, 128, 256, 512] {
            for scale in [1, 2] {
                let pixels = (size * scale).to_string();
                let suffix = if scale == 1 { "" } else { "@2x" };
                let target = set.join(format!("icon_{size}x{size}{suffix}.png"));
                let mut sips = self.command(Path::new("/usr/bin/sips"));
                self.invoke(
                    sips.args(["-z", &pixels, &pixels])
                        .arg(&src)
                        .arg("--out")
                        .arg(target),
                    0,
                )?;
            }
        }
        let mut iconutil = self.command(Path::new("/usr/bin/iconutil"));
        self.invoke(
            iconutil.args(["-c", "icns"]).arg(&set).arg("-o").arg(file),
            0,
        )?;
        fs::remove_dir_all(set).map_err(io)
    }

    fn verify_signature(&mut self, app: &Path) -> Fallible<()> {
        let mut command = self.command(Path::new("/usr/bin/codesign"));
        self.invoke(command.args(["--verify", "--deep", "--strict"]).arg(app), 0)?;
        Ok(())
    }
    fn read_plist(&mut self, path: &Path) -> Fallible<Value> {
        let mut tool = self.command(Path::new("/usr/bin/plutil"));
        let bytes = self.invoke(
            tool.args(["-convert", "json", "-o", "-", "--"]).arg(path),
            65536,
        )?;
        serde_json::from_slice(&bytes).map_err(io)
    }
    pub fn seal(&mut self) -> Fallible<()> {
        let stage = self.stage()?;
        stage.open()?;
        let app = stage.app.clone();
        let file = app.join("Contents/Info.plist");
        let props = Value::Object(stage.plist.clone());
        let build = self.info.as_ref().ok_or("missing release info")?;
        for key in [
            "CFBundleIdentifier",
            "CFBundleName",
            "CFBundleDisplayName",
            "CFBundleVersion",
            "CFBundleShortVersionString",
            "LSMinimumSystemVersion",
        ] {
            need(
                props[key].as_str().is_some_and(|s| !s.is_empty()),
                "required plist string missing",
            )?;
        }
        need(
            props["CFBundleExecutable"] == stage.executable
                && props["CFBundlePackageType"] == "APPL"
                && props["CFBundleVersion"] == build["version"]
                && props["CFBundleShortVersionString"] == build["version"]
                && props["CFBundleIdentifier"] == build["bundle_id"]
                && props["NSHighResolutionCapable"].is_boolean(),
            "inconsistent bundle properties",
        )?;
        if let Some(icon) = props.get("CFBundleIconFile") {
            input(
                &stage.resources(),
                icon.as_str().ok_or("invalid icon name")?,
            )?;
        }
        let exe = input(&app, &format!("Contents/MacOS/{}", stage.executable))?;
        let meta = stage.reserved("build-info.json")?;
        fs::write(
            meta,
            serde_json::to_string_pretty(build).map_err(io)? + "\n",
        )
        .map_err(io)?;
        let src = stage.parent.join("properties.json");
        fs::write(&src, serde_json::to_vec(&props).map_err(io)?).map_err(io)?;
        let mut plutil = self.command(Path::new("/usr/bin/plutil"));
        self.invoke(
            plutil
                .args(["-convert", "xml1", "-o"])
                .arg(&file)
                .arg("--")
                .arg(&src),
            0,
        )?;
        fs::remove_file(src).map_err(io)?;
        need(self.read_plist(&file)? == props, "plist round trip failed")?;
        let mut lipo = self.command(Path::new("/usr/bin/lipo"));
        self.invoke(lipo.arg(&exe).args(["-verify_arch", "arm64"]), 0)?;
        let mut sign = self.command(Path::new("/usr/bin/codesign"));
        self.invoke(
            sign.args(["--force", "--sign", "-", "--timestamp=none"])
                .arg(&app),
            0,
        )?;
        self.verify_signature(&app)?;
        self.bundle.as_mut().unwrap().sealed = true;
        Ok(())
    }
    #[cfg(target_os = "macos")]
    pub fn commit(mut self) -> Fallible<()> {
        use rustix::fs::{renameat_with, RenameFlags, CWD};
        let mut stage = self.bundle.take().ok_or("missing bundle")?;
        need(stage.sealed, "bundle not validated")?;
        directory(self.output.clone())?;
        let replace = match fs::symlink_metadata(&stage.dest) {
            Ok(m) => {
                need(m.is_dir(), "refusing to replace non-directory or link")?;
                let current = self.read_plist(&input(&stage.dest, "Contents/Info.plist")?)?;
                need(
                    current["CFBundleIdentifier"] == stage.plist["CFBundleIdentifier"],
                    "unrelated destination",
                )?;
                self.verify_signature(&stage.dest)?;
                true
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
            Err(e) => return Err(io(e)),
        };
        process::check(self.deadline)?;
        let flags = if replace {
            RenameFlags::EXCHANGE
        } else {
            RenameFlags::NOREPLACE
        };
        renameat_with(CWD, &stage.app, CWD, &stage.dest, flags).map_err(io)?;
        // On exchange the previous, caller-owned app must never be cleaned up.
        stage.keep = replace;
        if replace {
            eprintln!("Previous bundle retained at {}", stage.app.display());
        }
        Ok(())
    }
    #[cfg(not(target_os = "macos"))]
    pub fn commit(self) -> Fallible<()> {
        Err("requires macOS".into())
    }
}
