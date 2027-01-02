//! Bounded Unix process groups for the explicit build entry point.
use crate::Fallible;
use rustix::process::{kill_process_group, Pid, Signal};
use std::io::Read;
use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

static STOP: AtomicBool = AtomicBool::new(false);
pub fn install() -> Fallible<()> {
    ctrlc::set_handler(|| STOP.store(true, Ordering::SeqCst)).map_err(|e| e.to_string())
}
pub fn check(deadline: Instant) -> Fallible<()> {
    if STOP.load(Ordering::SeqCst) {
        Err("build cancelled".into())
    } else if Instant::now() >= deadline {
        Err("build wall-clock timeout".into())
    } else {
        Ok(())
    }
}

struct Group(Child, Pid);
impl Drop for Group {
    fn drop(&mut self) {
        // Cargo can leave a grandchild holding either pipe open.
        let _ = kill_process_group(self.1, Signal::KILL);
        let _ = self.0.wait();
    }
}

fn drain(
    stream: impl Read + Send + 'static,
    limit: usize,
    tail: bool,
) -> std::thread::JoinHandle<std::io::Result<(Vec<u8>, bool)>> {
    std::thread::spawn(move || {
        let mut data = Vec::new();
        let mut stream = stream;
        let mut buf = [0; 16384];
        let mut truncated = false;
        loop {
            let count = match stream.read(&mut buf) {
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                n => n?,
            };
            if count == 0 {
                return Ok((data, truncated));
            }
            if tail && count > limit - data.len() {
                let trim = (data.len() + count - limit).min(data.len());
                data.drain(..trim);
                truncated = true;
            }
            let keep = count.min(limit - data.len());
            data.extend_from_slice(&buf[..keep]);
            truncated |= keep != count;
        }
    })
}

pub fn run(cmd: &mut Command, deadline: Instant, limit: usize) -> Fallible<Vec<u8>> {
    check(deadline)?;
    let name = std::path::Path::new(cmd.get_program())
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let mut child = cmd
        .process_group(0)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{name}: {e}"))?;
    let pid = Pid::from_raw(child.id() as i32).ok_or("invalid process group")?;
    let out = drain(child.stdout.take().unwrap(), limit, false);
    let err = drain(child.stderr.take().unwrap(), 16384, true);
    let mut group = Group(child, pid);
    let status = loop {
        check(deadline)?;
        if let Some(exit) = group.0.try_wait().map_err(|e| e.to_string())? {
            break exit;
        }
        std::thread::sleep(Duration::from_millis(4));
    };
    drop(group);
    while !out.is_finished() || !err.is_finished() {
        check(deadline)?;
        std::thread::sleep(Duration::from_millis(2));
    }
    let (stdout, truncated) = out
        .join()
        .map_err(|_| "stdout thread")?
        .map_err(|e| e.to_string())?;
    let (stderr, _) = err
        .join()
        .map_err(|_| "stderr thread")?
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!(
            "{name}: {status} {}",
            String::from_utf8_lossy(&stderr).trim()
        ));
    }
    if truncated && limit != 0 {
        return Err(format!("{name}: output limit exceeded"));
    }
    Ok(stdout)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_and_reaped() {
        let end = Instant::now() + Duration::from_secs(5);
        let mut cmd = Command::new("/usr/bin/base64");
        #[cfg(target_os = "macos")]
        cmd.args(["-i", "/bin/sh"]);
        #[cfg(not(target_os = "macos"))]
        cmd.arg("/bin/sh");
        assert!(run(&mut cmd, end, 8).unwrap_err().contains("output limit"));
        let mut sleep = Command::new("/bin/sleep");
        sleep.arg("10");
        assert!(
            run(&mut sleep, Instant::now() + Duration::from_millis(80), 8)
                .unwrap_err()
                .contains("timeout")
        );
        assert!(run(&mut Command::new("/usr/bin/false"), end, 8).is_err());
    }
}
