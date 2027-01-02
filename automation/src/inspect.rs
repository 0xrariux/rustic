//! Optional inspection grants. Only for operator-selected, trusted, stationary trees.
use crate::{
    files::{Grants, LIMIT},
    process, Fallible,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};
type Rows = Vec<Vec<String>>;
pub struct Access {
    pub(crate) bounded: bool,
    pub(crate) collections: bool,
    pub(crate) stats: bool,
    pub(crate) destination: Option<(String, bool)>,
    trees: BTreeMap<String, PathBuf>,
    repo: Option<PathBuf>,
    left: usize,
    calls: usize,
    deadline: Instant,
}
fn err(x: impl ToString) -> String {
    x.to_string()
}
fn dir(p: &str) -> Fallible<PathBuf> {
    let root = Path::new(p);
    if !root.is_absolute()
        || root.parent().is_none()
        || !root.is_dir()
        || root.canonicalize().map_err(err)? != root
    {
        return Err("expected canonical directory".into());
    }
    Ok(root.into())
}
fn safe(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 1024
        && !s.contains(['\\', ':'])
        && !s.chars().any(char::is_control)
        && s.split('/').all(|c| {
            !c.is_empty()
                && !c.starts_with('.')
                && ![".pem", ".p12", ".key", ".env", ".cer"]
                    .iter()
                    .any(|e| c.to_ascii_lowercase().ends_with(e))
        })
}
impl Access {
    pub fn parse(opts: &[String]) -> Fallible<(Self, Grants)> {
        let mut trees = BTreeMap::new();
        let mut repo = None;
        let mut normal = vec![];
        let mut bounded = false;
        let mut collections = false;
        let mut stats = false;
        let mut destination = None;
        let mut it = opts.iter();
        while let Some(k) = it.next() {
            if k == "--bounded-output" && !bounded {
                bounded = true;
                continue;
            }
            if k == "--collections" && !collections {
                collections = true;
                continue;
            }
            if k == "--bounded-stats" && !stats {
                stats = true;
                continue;
            }
            let v = it.next().ok_or("missing grant")?;
            match k.as_str() {
                "--replace" | "--create" if destination.is_none() && safe(v) => {
                    Grants::parse(&["--stream".into(), v.clone()])?;
                    destination = Some((v.clone(), k == "--create"));
                }
                "--tree" if trees.len() < 4 && safe(v) && !trees.contains_key(v) => {
                    trees.insert(v.clone(), dir(it.next().ok_or("missing root")?)?);
                }
                "--repo" if repo.is_none() => {
                    repo = Some(dir(v)?);
                    process::install()?;
                }
                "--read" | "--write" | "--stream" => normal.extend([k.clone(), v.clone()]),
                _ => return Err("unexpected or duplicate inspection grant".into()),
            }
        }
        if let Some((name, _)) = &destination {
            if !bounded
                || normal
                    .chunks_exact(2)
                    .any(|p| p[0] == "--write" || p[1] == *name)
            {
                return Err("writer requires --bounded-output and exclusive grant".into());
            }
        }
        if collections && !bounded {
            return Err("collections require --bounded-output".into());
        }
        if stats && !bounded {
            return Err("statistics require --bounded-output".into());
        }
        Ok((
            Self {
                bounded,
                collections,
                stats,
                destination,
                trees,
                repo,
                left: 128 * LIMIT,
                calls: if bounded { 131072 } else { 2048 },
                deadline: Instant::now() + Duration::from_secs(90),
            },
            Grants::parse(&normal)?,
        ))
    }
    fn tick(&mut self, cost: usize) -> Fallible<()> {
        self.calls = self
            .calls
            .checked_sub(cost)
            .ok_or("inspection action limit")?;
        process::check(self.deadline)
    }
    fn path(&mut self, tree: &str, name: &str) -> Fallible<PathBuf> {
        self.tick(1)?;
        let mut p = self.trees.get(tree).ok_or("tree denied")?.clone();
        if name.is_empty() {
            return Ok(p);
        }
        if !safe(name) {
            return Err("unsafe relative path".into());
        }
        for c in name.split('/') {
            p.push(c);
            if fs::symlink_metadata(&p).map_err(err)?.is_symlink() {
                return Err("symlink denied".into());
            }
        }
        Ok(p)
    }
    pub fn regular(&mut self, t: &str, p: &str) -> Fallible<bool> {
        Ok(self.path(t, p)?.is_file())
    }
    pub fn list(&mut self, t: &str, p: &str, suffix: &str) -> Fallible<Rows> {
        let mut out = vec![];
        for (i, e) in fs::read_dir(self.path(t, p)?).map_err(err)?.enumerate() {
            if i >= 4096 {
                return Err("directory limit".into());
            }
            let e = e.map_err(err)?;
            let s = e
                .file_name()
                .into_string()
                .map_err(|_| "invalid filename")?;
            if !s.starts_with('.') && s.ends_with(suffix) {
                if !safe(&s) || !e.file_type().map_err(err)?.is_file() {
                    return Err("expected regular file".into());
                }
                out.push(vec![s])
            }
        }
        out.sort();
        Ok(out)
    }
    pub fn bytes(&mut self, t: &str, p: &str) -> Fallible<Vec<u8>> {
        let path = self.path(t, p)?;
        if !path.is_file() {
            return Err("expected regular file".into());
        }
        let f = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)
            .map_err(err)?;
        let mut data = vec![];
        let budget = self.left.min(8 * LIMIT);
        f.take(budget as u64 + 1)
            .read_to_end(&mut data)
            .map_err(err)?;
        if data.len() > budget {
            return Err("tree byte limit".into());
        }
        self.left -= data.len();
        Ok(data)
    }
    pub fn digest(&mut self, t: &str, p: &str) -> Fallible<Rows> {
        let b = self.bytes(t, p)?;
        let count = b
            .iter()
            .enumerate()
            .filter(|(i, c)| **c == b'\n' || (**c == b'\r' && b.get(i + 1) != Some(&b'\n')))
            .count()
            + usize::from(b.last().is_some_and(|c| !matches!(c, b'\r' | b'\n')));
        Ok(vec![vec![
            format!("{:x}", Sha256::digest(&b)),
            count.to_string(),
        ]])
    }
    fn git(&mut self, args: &[&str]) -> Fallible<String> {
        self.tick(512)?;
        let mut cmd = Command::new("/usr/bin/git");
        cmd.current_dir(self.repo.as_ref().ok_or("no repository grant")?)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_ALLOW_PROTOCOL", "")
            .args([
                "--no-optional-locks",
                "-c",
                "core.fsmonitor=false",
                "-c",
                "core.hooksPath=/dev/null",
            ])
            .args(args);
        String::from_utf8(process::run(&mut cmd, self.deadline, 32 * LIMIT)?).map_err(err)
    }
    pub fn revision(&mut self, name: &str) -> Fallible<String> {
        if name != "HEAD"
            && !(name.starts_with("refs/heads/")
                && safe(name)
                && name
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"/.-_".contains(&b)))
        {
            return Err("invalid branch".into());
        }
        Ok(self
            .git(&["rev-parse", "--verify", "--end-of-options", name])?
            .trim()
            .to_owned())
    }
    pub fn changes(&mut self, prefix: &str) -> Fallible<Value> {
        let mut counts = BTreeMap::<&str, usize>::new();
        let mut matches = 0usize;
        let text = self.git(&["status", "--porcelain=v1", "-uall"])?;
        for line in text.lines() {
            *counts
                .entry(line.get(..2).ok_or("bad status")?)
                .or_default() += 1;
            matches += usize::from(line.starts_with(prefix));
        }
        Ok(json!({"counts":counts,"matches":matches}))
    }
    pub fn captures(&mut self, s: &str, pat: &str) -> Fallible<Rows> {
        self.tick(4)?;
        if pat.len() > 512 || s.len() > LIMIT {
            return Err("pattern or input limit".into());
        }
        let re = regex::RegexBuilder::new(pat)
            .size_limit(LIMIT)
            .dfa_size_limit(LIMIT)
            .build()
            .map_err(err)?;
        let mut rows = vec![];
        let mut left = 2 * LIMIT;
        for caps in re.captures_iter(s) {
            if rows.len() >= 8192 {
                return Err("match limit".into());
            }
            let mut row = vec![];
            for c in caps.iter() {
                let value = c.map_or("", |x| x.as_str());
                left = left.checked_sub(32 + value.len()).ok_or("capture limit")?;
                row.push(value.to_owned());
            }
            rows.push(row);
        }
        Ok(rows)
    }
    pub fn binary_count(&mut self, t: &str, p: &str, pat: &str) -> Fallible<usize> {
        if pat.len() > 512 {
            return Err("pattern limit".into());
        }
        let data = self.bytes(t, p)?;
        let n = regex::bytes::RegexBuilder::new(pat)
            .unicode(false)
            .size_limit(LIMIT)
            .build()
            .map_err(err)?
            .find_iter(&data)
            .take(8193)
            .count();
        if n > 8192 {
            return Err("match limit".into());
        }
        Ok(n)
    }
}
