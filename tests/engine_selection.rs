//! The public AST entry point and the default CLI path stay available in every build.
use rustic_script::*;
use std::process::Command;

const SCRIPT: &str = r#"
fn answer() -> u128 {
    let mut n = 0;
    let keep = 40u64;
    for k in 1u128..=2u128 { n += k; }
    let pair: (u128, u64) = (n, keep);
    pair.0 + pair.1 as u128 - 1
}
fn main() { print_u64(answer() as u64); }
"#;

struct NoHost;
impl Platform for NoHost {
    fn host_call(&mut self, _: u16, _: &[u64], _: &mut [u64]) -> SrErr {
        panic!("no host effect expected")
    }
}

#[test]
fn public_call_remains_ast() {
    let mut m = Box::new(MEM_INIT);
    let mut c = Box::new(CHK_INIT);
    let api = &apis::TEST_API;
    assert!(check_source(SCRIPT, &mut m, &mut c, api));
    let mut ast = Box::new(INSTANCE_INIT);
    assert_eq!(
        call(SCRIPT, &m, &c, &mut ast, &mut NoHost, "answer", &[], 1000),
        SR_OK
    );
    assert_eq!(ast.result(), &[42, 0]);
    assert!(ast.fuel < 1000);
    #[cfg(feature = "bytecode")]
    {
        use rustic_script::bytecode::*;
        let mut code = vec![EMPTY; code_capacity(&m, &c)];
        let program = compile(&m, &c, api, &mut code).unwrap();
        let entry = check::fn_find_name(SCRIPT, &m, &c, "answer");
        drop((m, c));
        let mut stacks = Box::new(STACKS_INIT);
        let mut vm = Vm::new(&program, &mut stacks);
        assert_eq!(vm.call(entry, &[], 1000, &mut NoHost), SR_OK);
        assert_eq!(vm.result(), ast.result());
    }
}

#[test]
fn cli_selection_before_side_effects() {
    let path = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("selection.rs");
    std::fs::write(&path, SCRIPT).unwrap();
    let invoke = |cmd, flags: &[&str]| {
        let mut command = Command::new(env!("CARGO_BIN_EXE_rustic-script"));
        command.arg(cmd).arg(&path).arg("test");
        if cmd == "bench" {
            command.arg("1");
        }
        command.args(flags).output().unwrap()
    };
    for cmd in ["run", "bench"] {
        let default = invoke(cmd, &[]);
        assert!(default.status.success(), "{:?}", default.stderr);
        let selected = invoke(cmd, &["--engine", "bytecode"]);
        if cmd == "run" {
            assert_eq!(default.stdout, b"42\n");
        } else {
            assert!(!String::from_utf8_lossy(&default.stdout).contains("generation_ns="));
        }
        if cfg!(feature = "bytecode") {
            assert!(selected.status.success());
            let explicit = invoke(cmd, &["--engine=ast"]);
            assert!(explicit.status.success());
            if cmd == "run" {
                assert_eq!(explicit.stdout, default.stdout);
                assert_eq!(selected.stdout, default.stdout);
            } else {
                let steps = |bytes: &[u8]| {
                    String::from_utf8_lossy(bytes)
                        .split("steps/call: ")
                        .nth(1)
                        .unwrap()
                        .split_whitespace()
                        .next()
                        .unwrap()
                        .to_string()
                };
                assert_eq!(steps(&default.stdout), steps(&explicit.stdout));
                assert!(String::from_utf8_lossy(&selected.stdout).contains("generation_ns="));
            }
        } else {
            assert_eq!(selected.status.code(), Some(2));
            assert!(selected.stdout.is_empty());
            assert!(String::from_utf8_lossy(&selected.stderr).contains("--features bytecode"));
        }
    }
}

#[test]
#[cfg(feature = "bytecode")]
fn detached_cli_prints_strings_and_locates_traps() {
    let dir = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let file = dir.join("detached.rs");
    std::fs::write(
        &file,
        "fn main() {\n    print_str(\"before\");\n    assert!(false, \"after release\");\n}\n",
    )
    .unwrap();
    let run = |engine| {
        Command::new(env!("CARGO_BIN_EXE_rustic-script"))
            .arg("run")
            .arg(&file)
            .args(["test", "--engine", engine])
            .output()
            .unwrap()
    };
    let vm = run("bytecode");
    let ast = run("ast");
    assert_eq!(vm.status.code(), Some(1));
    assert_eq!(vm.stdout, b"before\n");
    assert_eq!(vm.stderr, ast.stderr);
    let err = String::from_utf8_lossy(&vm.stderr);
    for marker in ["detached.rs:3:5", "error[S0407]", "message: after release"] {
        assert!(err.contains(marker), "{err}");
    }
    let bench = Command::new(env!("CARGO_BIN_EXE_rustic-script"))
        .args([
            "bench",
            "tests/data/hvac.rs",
            "hvac",
            "2",
            "--engine",
            "bytecode",
        ])
        .output()
        .unwrap();
    assert!(bench.status.success());
    assert!(String::from_utf8_lossy(&bench.stdout).contains("retained_bytes=0 detach_ns="));
}
