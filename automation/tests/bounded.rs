#![cfg(feature = "inspection")]
#![forbid(unsafe_code)]
use std::process::Command;

#[test]
fn explicit_profile_both_engines() {
    for m in ["ast", "bytecode"] {
        if m == "bytecode" && !cfg!(feature = "bytecode") {
            continue;
        }
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_rustic-auto"));
        cmd.args(["inspect", "../examples/automation/bounded/main.rs"]);
        if m == "bytecode" {
            cmd.args(["--engine", m]);
        }
        let denied = cmd.output().unwrap();
        assert!(!denied.status.success());
        assert!(String::from_utf8_lossy(&denied.stderr).contains("--bounded-output"));
        let ok = cmd.arg("--bounded-output").output().unwrap();
        assert!(ok.status.success(), "{ok:?}");
        assert_eq!(ok.stdout, b"Lyon twice\n");
        assert!(ok.stderr.is_empty());
        assert!(!cmd
            .arg("--bounded-output")
            .output()
            .unwrap()
            .status
            .success());
    }
}
