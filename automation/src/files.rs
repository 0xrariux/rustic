//! Only granted leaf names in the caller's working directory are exposed to scripts.
use crate::Fallible;
use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

pub const LIMIT: usize = 1 << 20;
const MAX_FILES: usize = 16;

fn regular(path: &str) -> Fallible<bool> {
    match fs::symlink_metadata(path) {
        Ok(m) if m.is_file() => Ok(true),
        Ok(_) => Err(format!("expected a regular file: {path}")),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("{path}: {e}")),
    }
}

fn open(path: &str) -> Fallible<File> {
    regular(path)?;
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(path)
        .map_err(|e| format!("{path}: {e}"))?;
    if !f.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err(format!("expected a regular file: {path}"));
    }
    Ok(f)
}

pub fn bounded(reader: impl Read, budget: &mut usize) -> Fallible<String> {
    let mut data = Vec::new();
    reader
        .take(*budget as u64 + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    *budget = budget
        .checked_sub(data.len())
        .ok_or("input byte limit exceeded")?;
    String::from_utf8(data).map_err(|_| "invalid UTF-8 input".into())
}

pub fn source(path: &str) -> Fallible<String> {
    let mut remaining = LIMIT;
    bounded(open(path)?, &mut remaining)
}

#[derive(Default)]
pub struct Grants {
    reads: BTreeSet<String>,
    writes: BTreeSet<String>,
    streams: BTreeSet<String>,
}
impl Grants {
    pub fn parse(opts: &[String]) -> Fallible<Self> {
        if opts.len() > MAX_FILES * 2 || opts.len() % 2 != 0 {
            return Err(crate::USAGE.into());
        }
        let mut g = Self::default();
        for pair in opts.chunks_exact(2) {
            let name = &pair[1];
            if name.is_empty()
                || name.contains(['/', '\\'])
                || matches!(name.as_str(), "." | "..")
                || name.starts_with(".rustic-stage-")
                || name.chars().any(char::is_control)
                || g.reads.contains(name)
                || g.writes.contains(name)
                || g.streams.contains(name)
            {
                return Err(format!("invalid or duplicate grant: {name:?}"));
            }
            match pair[0].as_str() {
                "--read" => g.reads.insert(name.clone()),
                "--stream" => g.streams.insert(name.clone()),
                "--write" => g.writes.insert(name.clone()),
                _ => return Err(crate::USAGE.into()),
            };
        }
        Ok(g)
    }
    pub fn read(&self, name: &str, remaining: &mut usize) -> Fallible<String> {
        if !self.reads.contains(name) {
            return Err("read denied".into());
        }
        bounded(open(name)?, remaining)
    }
    pub(crate) fn stream(&self, name: &str) -> Fallible<File> {
        if !self.streams.contains(name) {
            return Err("stream denied".into());
        }
        open(name)
    }
    pub fn writable(&self, name: &str) -> Fallible<()> {
        if !self.writes.contains(name) {
            return Err("write denied".into());
        }
        regular(name)?;
        Ok(())
    }
}

struct Pending {
    tmp: String,
    backup: Option<String>,
    target: String,
}
impl Drop for Pending {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.tmp);
        if let Some(old) = &self.backup {
            let _ = fs::remove_file(old);
        }
    }
}

pub fn publish(
    files: BTreeMap<String, String>,
    emit: impl FnOnce() -> io::Result<()>,
) -> Fallible<()> {
    // Stage everything before replacing any target. The working directory must
    // be controlled by the caller and free of concurrent writers.
    let mut staged = Vec::new();
    for (i, (target, contents)) in files.into_iter().enumerate() {
        let tmp = format!(".rustic-stage-{}-{i}", std::process::id());
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        let mut p = Pending {
            tmp,
            backup: None,
            target,
        };
        f.write_all(contents.as_bytes())
            .and_then(|_| f.sync_all())
            .map_err(|e| e.to_string())?;
        if regular(&p.target)? {
            let old = format!("{}.old", p.tmp);
            fs::hard_link(&p.target, &old).map_err(|e| e.to_string())?;
            p.backup = Some(old);
        }
        staged.push(p);
    }
    emit().map_err(|e| e.to_string())?;
    for (i, p) in staged.iter().enumerate() {
        if let Err(e) = fs::rename(&p.tmp, &p.target) {
            let mut reason = e.to_string();
            for done in &mut staged[..i] {
                let restored = match done.backup.take() {
                    Some(ref old) => fs::rename(Path::new(old), &done.target),
                    None => fs::remove_file(&done.target),
                };
                if let Err(err) = restored {
                    reason.push_str(&format!(", rollback failed: {err}"))
                }
            }
            return Err(reason);
        }
    }
    Ok(())
}
