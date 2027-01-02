use std::process::Command;

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_rustic-auto"))
}
const EXAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../examples/automation/inspection/"
);
#[test]
fn separate_profiles() {
    let f = format!("{EXAMPLE}price.rs");
    for verb in ["run", "preview", "build"] {
        assert!(!cli().args([verb, &f]).output().unwrap().status.success())
    }
    let result = cli().args(["inspect", &f]).output().unwrap();
    assert_eq!(result.status.success(), cfg!(feature = "inspection"));
    if cfg!(feature = "inspection") {
        assert_eq!(result.stdout, b"3.02\n");
    }
}

#[cfg(feature = "inspection")]
#[test]
fn no_implicit_tree_reads() {
    let path = std::env::temp_dir()
        .canonicalize()
        .unwrap()
        .join(format!("inspection-{}", std::process::id()));
    std::fs::create_dir(&path).unwrap();
    std::fs::write(path.join("data"), b"a\rb\r\nc\n").unwrap();
    std::os::unix::fs::symlink("data", path.join("link")).unwrap();
    let f = format!("{EXAMPLE}summary.rs");
    assert!(!cli()
        .args(["inspect", &f, "--", "data"])
        .output()
        .unwrap()
        .status
        .success());
    for engine in ["ast", "bytecode"] {
        if engine == "bytecode" && !cfg!(feature = "bytecode") {
            continue;
        }
        for name in [
            "data",
            "link",
            "../data",
            "/etc/hosts",
            ".hidden",
            "other.key",
            "absent",
        ] {
            let mut command = cli();
            command.args(["inspect", &f]);
            if engine == "bytecode" {
                command.args(["--engine", engine]);
            }
            let r = command
                .args(["--tree", "sample"])
                .arg(&path)
                .args(["--", name])
                .output()
                .unwrap();
            assert_eq!(
                r.status.success(),
                name == "data",
                "{}",
                String::from_utf8_lossy(&r.stderr)
            );
            if name == "data" {
                assert!(r.stdout.ends_with(b"  3\n"))
            } else {
                assert!(r.stdout.is_empty())
            }
        }
    }
    std::fs::remove_dir_all(&path).unwrap();
}
