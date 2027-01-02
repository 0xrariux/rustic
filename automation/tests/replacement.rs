#![cfg(all(feature = "inspection", target_os = "macos"))]
#![forbid(unsafe_code)]
use std::{
    fs,
    os::unix::fs::{MetadataExt, PermissionsExt},
    path::PathBuf,
    process::{Command, Output},
};
struct Area(PathBuf);
impl Drop for Area {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
impl Area {
    fn run(&self, m: &str, source: &str, grants: &[&str]) -> Output {
        fs::write(self.0.join("task.rs"), source).unwrap();
        Command::new(env!("CARGO_BIN_EXE_rustic-auto"))
            .current_dir(&self.0)
            .args(["inspect", "task.rs", "--bounded-output", "--bounded-stats"])
            .args(if m == "bytecode" {
                vec!["--engine", m]
            } else {
                vec![]
            })
            .args(grants)
            .output()
            .unwrap()
    }
    fn clean(&self) {
        assert!(self.0.read_dir().unwrap().all(|e| !e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .starts_with(".rustic-stage-")));
    }
}

#[test]
fn explicit_commit_and_preserved_permissions() {
    let root = std::env::temp_dir().join(format!(
        "replace-{}-{:?}",
        std::process::id(),
        std::thread::current().id()
    ));
    fs::create_dir(&root).unwrap();
    let tmp = Area(root);
    fs::set_permissions(&tmp.0, fs::Permissions::from_mode(0o700)).unwrap();
    let program = include_str!("../../examples/automation/bounded/save.rs");
    let p = tmp.0.join("report.txt");
    let replace = &["--replace", "report.txt"];
    let create = &["--create", "report.txt"];
    for engine in ["ast", "bytecode"] {
        if engine == "bytecode" && !cfg!(feature = "bytecode") {
            continue;
        }
        assert!(!tmp.run(engine, program, replace).status.success());
        assert!(!p.exists());
        let created = tmp.run(engine, program, create);
        assert!(created.status.success(), "{created:?}");
        assert_eq!(p.metadata().unwrap().mode() & 0o777, 0o600);
        assert!(!tmp.run(engine, program, create).status.success());
        for mode in [0o600, 0o644, 0o664] {
            fs::write(&p, b"earlier").unwrap();
            fs::set_permissions(&p, fs::Permissions::from_mode(mode)).unwrap();
            let old = p.metadata().unwrap();
            for end in [
                "",
                "writer_commit(w); status(4);",
                "writer_commit(w); writer_commit(w);",
            ] {
                let out = tmp.run(engine, &program.replace("writer_commit(w);", end), replace);
                assert_eq!(out.status.success(), end.is_empty());
                assert_eq!(fs::read(&p).unwrap(), b"earlier");
                assert_eq!(old.ino(), p.metadata().unwrap().ino());
                tmp.clean();
            }
            let out = tmp.run(engine, program, replace);
            assert!(out.status.success(), "{out:?}");
            let after = p.metadata().unwrap();
            assert_eq!(after.mode() & 0o777, mode);
            assert_eq!(fs::read(&p).unwrap(), b"Total\n12\n");
            assert_ne!(after.ino(), old.ino());
            let same = tmp.run(engine, program, replace);
            assert!(same.status.success());
            assert!(String::from_utf8_lossy(&same.stderr).contains("writer=unchanged"));
            assert_eq!(after.ino(), p.metadata().unwrap().ino());
            tmp.clean();
        }
        fs::remove_file(&p).unwrap();
    }
}
