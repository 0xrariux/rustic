//! Authority for one explicitly trusted project. Never installed on sessions or run.
mod bundle;
use crate::process;
use crate::{files, Fallible};
use serde_json::Value;
use std::{
    collections::BTreeSet,
    env, fs,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

pub struct Build {
    root: PathBuf,
    output: PathBuf,
    target: PathBuf,
    tools: PathBuf,
    home: PathBuf,
    cache: PathBuf,
    tmp: PathBuf,
    resources: BTreeSet<String>,
    assemble: bool,
    deadline: Instant,
    budget: usize,
    packages: Option<Vec<Value>>,
    checkout: Option<(PathBuf, String)>,
    binary: Option<PathBuf>,
    info: Option<Value>,
    bundle: Option<bundle::Stage>,
}

fn io(e: impl ToString) -> String {
    e.to_string()
}
fn need(ok: bool, reason: &str) -> Fallible<()> {
    if ok {
        Ok(())
    } else {
        Err(reason.to_owned())
    }
}
fn leaf(s: &str) -> Fallible<()> {
    need(
        !s.is_empty()
            && s.len() <= 180
            && !s.starts_with(['.', '-'])
            && !s.contains(['/', '\\', ':'])
            && !s.chars().any(char::is_control),
        "unsafe leaf name",
    )
}
fn directory(p: PathBuf) -> Fallible<PathBuf> {
    need(
        p.is_absolute() && p.is_dir() && p.canonicalize().map_err(io)? == p,
        "expected an existing canonical directory",
    )?;
    Ok(p)
}
fn input(root: &Path, rel: &str) -> Fallible<PathBuf> {
    let mut p = root.to_owned();
    for part in rel.split('/') {
        leaf(part)?;
        p.push(part);
        need(
            !fs::symlink_metadata(&p).map_err(io)?.is_symlink(),
            "symlink in input",
        )?;
    }
    need(
        p.is_file() && p.metadata().map_err(io)?.len() <= 512 * 1024 * 1024,
        "invalid input file",
    )?;
    Ok(p)
}

impl Build {
    pub fn parse(opts: &[String]) -> Fallible<(Self, files::Grants)> {
        need(
            cfg!(all(target_os = "macos", target_arch = "aarch64")),
            "requires an Apple Silicon Mac",
        )?;
        need(
            opts.first().map(String::as_str) == Some("--trust-project"),
            "build requires --trust-project",
        )?;
        let root = directory(env::current_dir().map_err(io)?)?;
        let mut out = None;
        let mut target = None;
        let mut tools = None;
        let mut grants = Vec::new();
        let mut resources = BTreeSet::new();
        let mut seconds = 1800;
        let mut assemble = false;
        let mut iter = opts[1..].iter();
        while let Some(flag) = iter.next() {
            if flag == "--assemble" {
                assemble = true;
                continue;
            }
            let v = iter.next().ok_or("missing build option value")?;
            match flag.as_str() {
                "--output" if out.is_none() => {
                    leaf(v)?;
                    out = Some(directory(root.join(v))?)
                }
                "--target" if target.is_none() => target = Some(directory(v.into())?),
                "--tools" if tools.is_none() => tools = Some(directory(v.into())?),
                "--read" => grants.extend([flag.clone(), v.clone()]),
                "--resource" => {
                    input(&root, v)?;
                    resources.insert(v.clone());
                }
                "--timeout" => {
                    seconds = v.parse::<u64>().map_err(io)?;
                    need(
                        (1..=3600).contains(&seconds),
                        "timeout outside 1..3600 seconds",
                    )?;
                }
                _ => return Err("unexpected build option or grant".into()),
            }
        }
        let output = out.ok_or("--output DIR required")?;
        let target = target.ok_or("--target ABSOLUTE_DIR required")?;
        let tools = tools.ok_or("--tools ABSOLUTE_BIN_DIR required")?;
        need(
            !root.starts_with(&target)
                && !target.starts_with(&output)
                && !output.starts_with(&target),
            "invalid target overlap",
        )?;
        let home = directory(env::var_os("HOME").ok_or("HOME required")?.into())?;
        let cache = directory(
            env::var_os("CARGO_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".cargo")),
        )?;
        let tmp = env::temp_dir().canonicalize().map_err(io)?;
        let grants = files::Grants::parse(&grants)?;
        process::install()?;
        Ok((
            Self {
                root,
                output,
                target,
                tools,
                home,
                cache,
                tmp,
                resources,
                assemble,
                deadline: Instant::now() + Duration::from_secs(seconds),
                budget: 64,
                packages: None,
                checkout: None,
                binary: None,
                info: None,
                bundle: None,
            },
            grants,
        ))
    }

    fn command(&self, exe: &Path) -> Command {
        let mut cmd = Command::new(exe);
        cmd.env_clear()
            .current_dir(&self.root)
            .env("HOME", &self.home)
            .env("CARGO_HOME", &self.cache)
            .env(
                "PATH",
                format!(
                    "{}:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin",
                    self.tools.display()
                ),
            )
            .env("TMPDIR", &self.tmp)
            .env("LC_ALL", "en_US.UTF-8")
            .env("CARGO_NET_OFFLINE", "true")
            .env("CARGO_TARGET_DIR", &self.target)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_OPTIONAL_LOCKS", "0")
            .env("GIT_CONFIG_COUNT", "1")
            .env("GIT_CONFIG_KEY_0", "core.hooksPath")
            .env("GIT_CONFIG_VALUE_0", "/dev/null");
        cmd
    }
    fn invoke(&mut self, cmd: &mut Command, cap: usize) -> Fallible<Vec<u8>> {
        self.budget = self.budget.checked_sub(1).ok_or("build action limit")?;
        process::run(cmd, self.deadline, cap)
    }
    fn git(&mut self, dir: PathBuf, args: &[&str]) -> Fallible<String> {
        let mut git = self.command(Path::new("/usr/bin/git"));
        String::from_utf8(self.invoke(git.current_dir(dir).args(args), 65536)?)
            .map(|s| s.trim().into())
            .map_err(io)
    }
    pub fn revision(&mut self) -> Fallible<String> {
        self.git(self.root.clone(), &["rev-parse", "HEAD"])
    }
    pub fn sources(&mut self) -> Fallible<Vec<Vec<String>>> {
        need(self.packages.is_none(), "metadata already loaded")?;
        let mut cmd = self.command(&self.tools.join("cargo"));
        let data = self.invoke(
            cmd.args(["metadata", "--locked", "--offline", "--format-version", "1"]),
            16 << 20,
        )?;
        let mut doc: Value = serde_json::from_slice(&data).map_err(io)?;
        need(
            doc["target_directory"].as_str() == self.target.to_str(),
            "unexpected Cargo target",
        )?;
        let Value::Array(packages) = doc["packages"].take() else {
            return Err("no packages".into());
        };
        need(packages.len() <= 4096, "package limit")?;
        let mut rows: Vec<Vec<String>> = packages
            .iter()
            .map(|p| {
                vec![
                    p["name"].as_str().unwrap_or_default().into(),
                    p["source"].as_str().unwrap_or_default().into(),
                ]
            })
            .collect();
        rows.sort_unstable();
        self.packages = Some(packages);
        Ok(rows)
    }
    pub fn checkout(&mut self, name: &str, levels: usize, pin: &str) -> Fallible<bool> {
        need(
            levels <= 8 && self.checkout.is_none(),
            "invalid checkout request",
        )?;
        let packages = self.packages.as_ref().ok_or("run cargo_sources first")?;
        let mut found = packages.iter().filter(|p| p["name"] == name);
        let manifest = found
            .next()
            .and_then(|p| p["manifest_path"].as_str())
            .ok_or("missing package")?;
        need(found.next().is_none(), "ambiguous checkout")?;
        let dir = directory(
            Path::new(manifest)
                .ancestors()
                .nth(levels + 1)
                .ok_or("invalid depth")?
                .to_owned(),
        )?;
        need(
            dir.starts_with(self.cache.join("git/checkouts")),
            "outside Cargo checkouts",
        )?;
        let ok = self.git(dir.clone(), &["rev-parse", "HEAD"])? == pin
            && self
                .git(
                    dir.clone(),
                    &["status", "--porcelain", "--untracked-files=no"],
                )?
                .is_empty();
        if ok {
            self.checkout = Some((dir, name.into()))
        }
        Ok(ok)
    }
    fn cargo(&self, name: &str, min: &str) -> Fallible<Command> {
        leaf(name)?;
        need(
            self.binary.is_none()
                && min.len() < 32
                && min
                    .split('.')
                    .all(|c| !c.is_empty() && c.bytes().all(|v| v.is_ascii_digit())),
            "invalid deployment target or duplicate build",
        )?;
        need(
            name.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'),
            "invalid binary name",
        )?;
        let mut flags = vec![format!(
            "--remap-path-prefix={}=/build/{name}",
            self.root.display()
        )];
        if let Some((dir, label)) = &self.checkout {
            flags.push(format!(
                "--remap-path-prefix={}=/build/{label}",
                dir.display()
            ));
        }
        flags.push(format!(
            "--remap-path-prefix={}=/build/host",
            self.home.display()
        ));
        let mut cargo = self.command(&self.tools.join("cargo"));
        cargo
            .env("MACOSX_DEPLOYMENT_TARGET", min)
            .env("CARGO_ENCODED_RUSTFLAGS", flags.join("\x1f"));
        Ok(cargo)
    }

    /// Keep a test build on the same remapped paths as the application.
    pub fn tests(&mut self, name: &str, min: &str, first: &str, second: &str) -> Fallible<String> {
        need(
            !self.assemble && first != second,
            "expected two distinct tests before building",
        )?;
        for test in [first, second] {
            leaf(test)?;
            need(
                test.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')),
                "invalid test name",
            )?;
        }
        let mut cargo = self.cargo(name, min)?;
        cargo.args([
            "test",
            "--release",
            "--locked",
            "--offline",
            "--test",
            first,
            "--test",
            second,
        ]);
        String::from_utf8(self.invoke(&mut cargo, files::LIMIT)?).map_err(io)
    }

    pub fn binary(&mut self, name: &str, min: &str, debug: bool) -> Fallible<Value> {
        let mut cargo = self.cargo(name, min)?;
        let profile = if debug { "debug" } else { "release" };
        if !self.assemble {
            cargo.args(["build", "--offline", "--locked", "--bin", name]);
            if !debug {
                cargo.arg("--release");
            }
            self.invoke(&mut cargo, 0)?;
        }
        let binary = input(&self.target, &format!("{profile}/{name}"))?;
        let mut probe = self.command(&binary);
        let data = self.invoke(probe.arg("--release-info"), 65536)?;
        let info: Value = serde_json::from_slice(&data).map_err(io)?;
        need(info.is_object(), "expected release information")?;
        self.info = Some(info.clone());
        self.binary = Some(binary);
        Ok(info)
    }
    fn resource(&self, name: &str) -> Fallible<PathBuf> {
        need(self.resources.contains(name), "resource not granted")?;
        input(&self.root, name)
    }
}
