//! One opt-in write in a private working directory. Callers must cooperate
//! on the directory lock. No path check can exclude an uncooperative rename.
use crate::{files::LIMIT, Fallible};
use sha2::{Digest, Sha256};
use std::fs::{self, File, Metadata, OpenOptions, Permissions};
use std::io::{self, Read, Seek, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};

fn err(e: impl ToString) -> String {
    e.to_string()
}

#[derive(PartialEq)]
struct Version {
    dev: u64,
    ino: u64,
    size: u64,
    mode: u32,
    changed: (i64, i64),
    modified: (i64, i64),
}
impl Version {
    fn of(m: &Metadata) -> Self {
        Self {
            dev: m.dev(),
            ino: m.ino(),
            size: m.len(),
            mode: m.mode() & 0o777,
            changed: (m.ctime(), m.ctime_nsec()),
            modified: (m.mtime(), m.mtime_nsec()),
        }
    }
}

fn identity(f: &File, name: &str) -> Fallible<Metadata> {
    let m = f.metadata().map_err(err)?;
    let other = fs::symlink_metadata(name).map_err(err)?;
    if m.dev() != other.dev() || m.ino() != other.ino() {
        return Err("path changed".into());
    }
    Ok(m)
}

#[cfg(target_os = "macos")]
fn policy(f: &File, name: &str, parent: bool) -> Fallible<Version> {
    let m = identity(f, name)?;
    if m.uid() != rustix::process::geteuid().as_raw()
        || m.gid() != rustix::process::getegid().as_raw()
        || m.mode() & 0o7000 != 0
        || std::os::macos::fs::MetadataExt::st_flags(&m) != 0
    {
        return Err("unsupported owner, group, flags or special mode".into());
    }
    if parent {
        if !m.is_dir() || m.mode() & 0o777 != 0o700 {
            return Err("private directory (0700) required".into());
        }
    } else if !m.is_file() || m.nlink() != 1 || m.mode() & 0o600 != 0o600 {
        return Err("expected single-link owner-readable and writable file".into());
    }
    // Query by descriptor. Fail closed on an oversized list. macOS assigns
    // provenance automatically, and it is outside the preserved metadata.
    let mut names = [0u8; 4096];
    let n = rustix::fs::flistxattr(f, &mut names[..]).map_err(err)?;
    if names[..n]
        .split(|b| *b == 0)
        .any(|s| !s.is_empty() && s != b"com.apple.provenance")
    {
        return Err("extended attributes unsupported".into());
    }
    // Darwin lists ACL entries on separate lines, including when '@' masks '+'.
    let r = std::process::Command::new("/bin/ls")
        .env_clear()
        .env("LC_ALL", "C")
        .args(["-ldne", &format!("./{name}")])
        .output()
        .map_err(err)?;
    if !r.status.success()
        || !r.stderr.is_empty()
        || r.stdout.is_empty()
        || r.stdout.iter().filter(|&&b| b == b'\n').count() != 1
        || r.stdout.get(10) == Some(&b'+')
    {
        return Err("ACL present or metadata unavailable".into());
    }
    Ok(Version::of(&m))
}
#[cfg(not(target_os = "macos"))]
fn policy(_: &File, _: &str, _: bool) -> Fallible<Version> {
    Err("transactional writes require macOS".into())
}

fn checksum(f: &mut File, limit: u64) -> Fallible<[u8; 32]> {
    f.rewind().map_err(err)?;
    let mut hash = Sha256::new();
    let n = io::copy(&mut f.take(limit + 1), &mut hash).map_err(err)?;
    if n != limit {
        return Err("file length changed".into());
    }
    Ok(hash.finalize().into())
}

struct Original {
    file: File,
    version: Version,
    digest: [u8; 32],
}
struct Stage {
    name: String,
    file: File,
    visible: bool,
}
impl Drop for Stage {
    fn drop(&mut self) {
        if !self.visible && identity(&self.file, &self.name).is_ok() {
            let _ = fs::remove_file(&self.name);
        }
    }
}

pub(crate) struct Transaction {
    name: String,
    original: Option<Original>,
    stage: Stage,
    hash: Sha256,
    written: u64,
    commit: bool,
    _lock: File,
}
impl Write for Transaction {
    fn write(&mut self, data: &[u8]) -> io::Result<usize> {
        if self.commit {
            return Err(io::Error::other("writer already sealed"));
        }
        let n = self.stage.file.write(data)?;
        self.hash.update(&data[..n]);
        self.written += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.stage.file.flush()
    }
}
fn absent(name: &str) -> Fallible<()> {
    match fs::symlink_metadata(name) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        _ => Err("destination must be absent".into()),
    }
}
impl Transaction {
    pub(crate) fn begin(name: &str, create: bool) -> Fallible<Self> {
        let dir = File::open(".").map_err(err)?;
        rustix::fs::flock(&dir, rustix::fs::FlockOperation::NonBlockingLockExclusive)
            .map_err(|e| format!("directory lock unavailable: {e}"))?;
        policy(&dir, ".", true)?;
        let original = if create {
            absent(name)?;
            None
        } else {
            if !fs::symlink_metadata(name).map_err(err)?.is_file() {
                return Err("expected regular destination".into());
            }
            let mut file = OpenOptions::new()
                .read(true)
                .write(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(name)
                .map_err(err)?;
            let version = policy(&file, name, false)?;
            if version.size > (128 * LIMIT) as u64 {
                return Err("destination exceeds 128 MiB".into());
            }
            let digest = checksum(&mut file, version.size)?;
            Some(Original {
                file,
                version,
                digest,
            })
        };
        let tmp = format!(".rustic-stage-{}-new", std::process::id());
        let file = OpenOptions::new()
            .create_new(true)
            .read(true)
            .write(true)
            .mode(0o600)
            .open(&tmp)
            .map_err(err)?;
        let stage = Stage {
            name: tmp,
            file,
            visible: false,
        };
        if policy(&stage.file, &stage.name, false)?.mode != 0o600 {
            return Err("expected private temporary".into());
        }
        Ok(Self {
            name: name.into(),
            original,
            stage,
            hash: Sha256::new(),
            written: 0,
            commit: false,
            _lock: dir,
        })
    }
    pub(crate) fn reader(&mut self) -> Fallible<File> {
        let old = self.original.as_mut().ok_or("no original to read")?;
        old.file.rewind().map_err(err)?;
        old.file.try_clone().map_err(err)
    }
    pub(crate) fn seal(&mut self) -> Fallible<()> {
        if self.commit {
            return Err("writer already sealed".into());
        }
        self.commit = true;
        Ok(())
    }
    pub(crate) fn sealed(&self) -> bool {
        self.commit
    }
    pub(crate) fn finish(mut self) -> Fallible<&'static str> {
        if !self.commit {
            return Ok("unchanged");
        }
        self.flush().map_err(err)?;
        let mode = self.original.as_ref().map_or(0o600, |o| o.version.mode);
        let st = &mut self.stage;
        st.file
            .set_permissions(Permissions::from_mode(mode))
            .map_err(err)?;
        st.file.sync_all().map_err(err)?;
        let digest: [u8; 32] = self.hash.finalize().into();
        if checksum(&mut st.file, self.written)? != digest {
            return Err("incomplete staged file".into());
        }
        policy(&self._lock, ".", true)?;
        let prepared = policy(&st.file, &st.name, false)?;
        if prepared.mode != mode || prepared.size != self.written {
            return Err("staged metadata changed".into());
        }
        if let Some(old) = self.original.as_mut() {
            if checksum(&mut old.file, old.version.size)? != old.digest
                || policy(&old.file, &self.name, false)? != old.version
            {
                return Err("destination changed".into());
            }
            if old.digest == digest {
                return Ok("unchanged");
            }
        } else {
            absent(&self.name)?;
        }
        if Version::of(&identity(&st.file, &st.name)?) != prepared {
            return Err("temporary changed".into());
        }
        if self.original.is_some() {
            fs::rename(&st.name, &self.name).map_err(err)?;
        } else {
            #[cfg(target_os = "macos")]
            rustix::fs::renameat_with(
                &self._lock,
                st.name.as_str(),
                &self._lock,
                self.name.as_str(),
                rustix::fs::RenameFlags::NOREPLACE,
            )
            .map_err(err)?;
            #[cfg(not(target_os = "macos"))]
            return Err("exclusive creation unsupported".into());
        }
        st.visible = true;
        self._lock
            .sync_all()
            .map_err(|e| format!("new file visible, persistence unconfirmed: {e}"))?;
        Ok(if self.original.is_some() {
            "replaced"
        } else {
            "created"
        })
    }
}
