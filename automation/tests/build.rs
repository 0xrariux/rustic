use std::process::Command;

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_rustic-auto"))
}

const SAMPLE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../examples/automation/macos/demo/package.rs"
);

#[test]
fn build_api_is_not_in_the_ordinary_host() {
    let run = cli().args(["run", SAMPLE]).output().unwrap();
    assert!(!run.status.success());
    assert!(String::from_utf8_lossy(&run.stderr).contains("build_preview"));
    let build = cli().args(["build", SAMPLE]).output().unwrap();
    assert!(!build.status.success());
    #[cfg(feature = "macos-build")]
    if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        assert!(String::from_utf8_lossy(&build.stderr).contains("--trust-project"));
    }
}

#[test]
fn preview_has_no_grants() {
    let preview = cli().args(["preview", SAMPLE]).output().unwrap();
    assert_eq!(preview.status.success(), cfg!(feature = "macos-build"));
    if cfg!(feature = "macos-build") {
        assert!(preview.stdout.starts_with(b"Preview only"));
    }
    for option in ["--read", "--write", "--resource", "--tools"] {
        let out = cli()
            .args(["preview", SAMPLE, option, "x"])
            .output()
            .unwrap();
        assert!(!out.status.success());
    }
}

#[cfg(feature = "macos-build")]
#[test]
fn preview_cannot_call_a_tool_even_if_the_script_requests_one() {
    let file = std::env::temp_dir().join(format!("preview-{}.rs", std::process::id()));
    let mut f = std::fs::File::create_new(&file).unwrap();
    use std::io::Write;
    writeln!(f, "fn main() {{ let packages = cargo_sources(); }}").unwrap();
    drop(f);
    let out = cli().arg("preview").arg(&file).output().unwrap();
    std::fs::remove_file(file).unwrap();
    assert!(!out.status.success());
    assert!(String::from_utf8_lossy(&out.stderr).contains("no build authority"));
}
