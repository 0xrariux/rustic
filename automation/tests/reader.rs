#![forbid(unsafe_code)]
use rustic_auto::{Call, Engine, Grants, ResourceProbe, Session};

#[test]
fn permissions_and_invocation_lifetimes() {
    let script = r#"fn scan(mode:u64) {
        let keep=text("");
        if mode==12 { let bad=reader_open("Cargo.toml","lossy"); }
        let file=reader_open("Cargo.toml","strict");
        if mode==1 { let other=reader_open("Cargo.toml","replace"); }
        if mode==2 { reader_close(file); reader_close(file); }
        if mode==3 { let early=reader_block(file); }
        let kind=reader_next(file);
        let view=reader_block(file);
        let copy=trim(view);
        append(keep,view);
        if mode==4 {reader_close(file); stdout(view);}
        if mode==9 {push(view,"mutate");}
        if mode==10 {return;}
        if mode==11 {
            let end=reader_next(file);
            if end!=0 || reader_next(file)!=0 {status(5);}
            reader_close(file);
            stdout(keep);
            return;
        }
        if mode==5 {let next=reader_next(file); let replacement=text("new"); stdout(copy);}
        if mode==6 {while true {}}
        if mode==7 {status(4);return;}
        if mode==8 {reader_close(file);let other=reader_open("Cargo.toml","strict");let stale=reader_next(file);}
        reader_close(file);
        stdout(keep);
    }"#;
    let probe = ResourceProbe::default();
    for engine in [Engine::Ast, Engine::Bytecode] {
        if engine == Engine::Bytecode && !cfg!(feature = "bytecode") {
            continue;
        }
        let mut session = Session::prepare(script, "scan", engine).unwrap();
        for _ in 0..3 {
            for n in [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 0] {
                let r = session.call(Call {
                    grants: Grants::parse(&["--stream".into(), "Cargo.toml".into()]).unwrap(),
                    slots: vec![n],
                    probe: Some(probe.clone()),
                    fuel: 10000,
                    ..Call::default()
                });
                match n {
                    0 | 11 => {
                        let out = r.unwrap();
                        assert_eq!(out.code, 0);
                        assert_eq!(out.stdout, include_str!("../Cargo.toml"));
                    }
                    10 => assert_eq!(r.unwrap().code, 0),
                    7 => assert_eq!(r.unwrap().code, 4),
                    _ => assert!(r.is_err(), "expected a trap for mode {n}"),
                }
                assert_eq!(probe.live(), 0);
            }
            let denied = session.call(Call {
                slots: vec![0],
                grants: Grants::parse(&["--read".into(), "Cargo.toml".into()]).unwrap(),
                probe: Some(probe.clone()),
                ..Call::default()
            });
            assert!(denied.unwrap_err().contains("stream denied"));
            assert_eq!(probe.live(), 0);
        }
    }
    for name in [".", "..", "a/b", "a\\b", "a\rb", ".rustic-stage-x", ""] {
        assert!(Grants::parse(&["--stream".into(), name.into()]).is_err());
    }
    assert!(Grants::parse(&["--stream".into(), "x".into(), "--write".into(), "x".into()]).is_err());
}

#[test]
fn failure_does_not_publish_a_prefix() {
    use std::{fs, os::unix::fs::symlink, process::Command};
    let d = std::env::temp_dir().join(format!("reader-test-{}", std::process::id()));
    fs::create_dir(&d).unwrap();
    let mut b = vec![b'x'; 300000];
    b.extend_from_slice(b"\xf0\x9f");
    fs::write(d.join("data"), b).unwrap();
    fs::write(d.join("out"), "original").unwrap();
    fs::write(
        d.join("sample.rs"),
        r#"fn main(){
        let r=reader_open("data","strict");
        write_file("out",text("uncommitted"));
        while reader_next(r)!=0 {stdout(reader_block(r));}
        reader_close(r);
    }"#,
    )
    .unwrap();
    for mode in ["ast", "bytecode"] {
        if mode == "bytecode" && !cfg!(feature = "bytecode") {
            continue;
        }
        let cmd = || {
            Command::new(env!("CARGO_BIN_EXE_rustic-auto"))
                .current_dir(&d)
                .args(["run", "sample.rs", "--stream", "data", "--write", "out"])
                .args(if cfg!(feature = "bytecode") {
                    vec!["--engine", mode]
                } else {
                    Vec::new()
                })
                .output()
                .unwrap()
        };
        let r = cmd();
        assert!(!r.status.success() && r.stdout.is_empty());
        assert!(String::from_utf8_lossy(&r.stderr).contains("byte 300000"));
        assert_eq!(fs::read(d.join("out")).unwrap(), b"original");
        fs::rename(d.join("data"), d.join("real")).unwrap();
        symlink("real", d.join("data")).unwrap();
        assert!(!cmd().status.success());
        fs::remove_file(d.join("data")).unwrap();
        fs::rename(d.join("real"), d.join("data")).unwrap();
    }
    fs::remove_dir_all(d).unwrap();
}
