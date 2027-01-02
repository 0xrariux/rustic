use crate::{
    analyze::{analyze, fingerprint},
    Options,
};
use rustic_auto::tooling;
use serde_json::{json, Value};
use std::{
    env, fs,
    io::{Read, Seek, Write},
    os::unix::fs::{DirBuilderExt, PermissionsExt},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};
type Result<T> = std::result::Result<T, String>;

struct Private(PathBuf);
impl Private {
    fn new() -> Result<Self> {
        let dir = env::temp_dir().join(format!(
            "rustic-dev-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&dir)
            .map_err(|e| e.to_string())?;
        Ok(Self(dir))
    }
}
impl Drop for Private {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn executable(p: &Path) -> bool {
    p.is_absolute()
        && p.is_file()
        && p.metadata()
            .is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
}
fn resolve(name: &str, key: &str) -> Option<PathBuf> {
    if let Some(value) = env::var_os(key) {
        let p = PathBuf::from(value);
        return executable(&p).then_some(p);
    }
    let home = PathBuf::from(env::var_os("HOME").unwrap_or_default());
    let mut dirs = vec![home.join(".local/bin"), home.join(".cargo/bin")];
    dirs.extend(env::split_paths(&env::var_os("PATH").unwrap_or_default()));
    dirs.into_iter()
        .map(|d| d.join(name))
        .find(|p| executable(p))
}
pub fn doctor(o: &Options) -> Result<(Value, bool)> {
    let host = resolve("rustic-auto", "RUSTIC_AUTO_BIN");
    let fmt = resolve("rustfmt", "RUSTIC_RUSTFMT");
    let dir = Private::new()?;
    let output = |path: &Path, args: &[&str]| {
        let out = Command::new(path)
            .args(args)
            .current_dir(&dir.0)
            .stdin(Stdio::null())
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    let version = host.as_ref().and_then(|p| output(p, &["--version"]));
    let probe = |big: bool, vm: bool| -> Option<bool> {
        let path = host.as_ref()?;
        let code = if big {
            r#"fn main(){stdout(big_text(big_from_u128(42u128)));}"#
        } else {
            r#"fn main(){stdout(text("42"));}"#
        };
        fs::write(dir.0.join("probe.rs"), code).ok()?;
        let mut args = vec!["run", "probe.rs"];
        if vm {
            args.extend(["--engine", "bytecode"])
        }
        Some(output(path, &args).as_deref() == Some("42"))
    };
    let ast = probe(false, false) == Some(true);
    let vm = ast.then(|| probe(false, true) == Some(true));
    let big = ast.then(|| probe(true, false) == Some(true));
    let reader = host
        .as_ref()
        .and_then(|p| output(p, &["--reader-profile"]))
        .as_deref()
        == Some("stream-reader-v1");
    let build = host
        .as_ref()
        .and_then(|p| output(p, &["--build-profile"]))
        .as_deref()
        == Some("macos-build-v1");
    let inspection = host
        .as_ref()
        .and_then(|p| output(p, &["--inspection-profile"]))
        .as_deref()
        == Some("inspection-v1");
    let collections = inspection
        && host
            .as_ref()
            .and_then(|p| output(p, &["--collections-profile"]))
            .as_deref()
            == Some("collections-v1");
    let compatible = ast
        && (!o.inspect() || inspection)
        && (!o.build() || build)
        && version == Some(format!("rustic-auto {}", tooling::VERSION))
        && (!o.big() || big == Some(true))
        && (!o.supports_vm() || vm == Some(true));
    Ok((
        json!({"schema":1,"dev":env::current_exe().ok(),"version":env!("CARGO_PKG_VERSION"),"host":host,"hostVersion":version,"expected":tooling::VERSION,"ast":ast,"bytecode":vm,"bigint":big,"reader":reader,"inspection":inspection,"collections":collections,"macosBuild":build,"buildHint":(!build).then_some("macos-build unavailable. Stable 0.2.0 cannot build apps."),"profile":o.profile,"compatible":compatible,"capabilities":if ast{"probed"}else{"unknown"},"rustfmt":fmt,"rustfmtVersion":fmt.as_ref().and_then(|p|output(p,&["--version"]))}),
        compatible,
    ))
}

pub fn format(o: &Options, source: &str, before: &rustic_script::Mem) -> Result<String> {
    let windows = source.contains("\r\n");
    if source.replace("\r\n", "").contains(['\r', '\n']) && (windows || source.contains('\r')) {
        return Err("Mixed or unsupported newlines. Original kept.".into());
    }
    let dir = Private::new()?;
    let config = dir.0.join("rustfmt.toml");
    fs::write(&config, "edition = \"2021\"\nnewline_style = \"Unix\"\n")
        .map_err(|e| e.to_string())?;
    let formatter = resolve("rustfmt", "RUSTIC_RUSTFMT")
        .ok_or("rustfmt unavailable. Install the rustfmt component to format.")?;
    let pass = |input: &str| -> Result<String> {
        // File-backed stdin avoids pipe deadlocks, even for large inputs.
        let mut f = fs::File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .open(dir.0.join("input"))
            .map_err(|e| e.to_string())?;
        fs::remove_file(dir.0.join("input")).map_err(|e| e.to_string())?;
        f.write_all(input.as_bytes())
            .and_then(|_| f.rewind())
            .map_err(|e| e.to_string())?;
        let res = Command::new(&formatter)
            .current_dir(&dir.0)
            .env_remove("RUSTFMT_CONFIG_PATH")
            .args([
                "--emit",
                "stdout",
                "--config",
                "skip_children=true",
                "--config-path",
            ])
            .arg(&config)
            .stdin(f)
            .output()
            .map_err(|e| e.to_string())?;
        if !res.status.success() {
            return Err(format!(
                "rustfmt failed: {}",
                String::from_utf8_lossy(&res.stderr)
            ));
        }
        let mut remaining = tooling::LIMIT;
        let out = tooling::bounded(res.stdout.as_slice(), &mut remaining)?;
        Ok(if windows {
            out.replace("\r\n", "\n").replace('\n', "\r\n")
        } else {
            out
        })
    };
    let out = pass(source)?;
    let check = analyze(o, &out);
    if !check.diagnostics.is_empty()
        || fingerprint(source, before) != fingerprint(&out, &check.memory)
        || pass(&out)? != out
    {
        return Err("Formatting would change tokens, comments or the checked structure, or is not stable. Original kept.".into());
    }
    Ok(out)
}

pub fn replace(path: &str, old: &str, new: &str) -> Result<()> {
    if old == new {
        return Ok(());
    }
    let mut file = fs::File::options()
        .read(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    let mut current = String::new();
    (&mut file)
        .take((tooling::LIMIT + 1) as u64)
        .read_to_string(&mut current)
        .map_err(|e| e.to_string())?;
    if current != old
        || fs::symlink_metadata(path)
            .map_err(|e| e.to_string())?
            .is_symlink()
    {
        return Err("File changed. Check it again.".into());
    }
    let mut write = |s: &str| {
        file.rewind()?;
        file.write_all(s.as_bytes())?;
        file.set_len(s.len() as u64)
    };
    if let Err(e) = write(new) {
        let _ = write(old);
        return Err(e.to_string());
    }
    Ok(())
}
