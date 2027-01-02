#![forbid(unsafe_code)]
use rustic_auto::{Call, Engine, Event, Grants, ResourceProbe, Session};
use rustic_script::{
    check::TY_U64,
    platform::{ht, HostDef, HostFnDef},
};

fn engines() -> Vec<Engine> {
    if cfg!(feature = "bytecode") {
        vec![Engine::Ast, Engine::Bytecode]
    } else {
        vec![Engine::Ast]
    }
}
fn input(x: u64) -> Call {
    Call {
        slots: vec![x],
        ..Call::default()
    }
}

#[test]
fn reuse_and_transactional_reload() {
    assert_eq!(Engine::default(), Engine::Ast);
    for engine in engines() {
        let mut s = Session::prepare("fn inc(x:u64)->u64{x+1}", "inc", engine).unwrap();
        for x in 0..1000 {
            let r = s.call(input(x)).unwrap();
            assert_eq!(r.values, [x + 1]);
            assert_eq!(r.version, 1);
        }
        let stats = s.stats();
        assert_eq!(stats.checks, 1);
        assert_eq!(stats.generations, u64::from(engine == Engine::Bytecode));
        assert_eq!(
            stats.retained_compiler_bytes == 0,
            engine == Engine::Bytecode
        );
        assert!(s.call(Call::default()).is_err());
        assert_eq!(s.reload("fn inc(x:u64)->u64{x+2}").unwrap(), 2);
        let err = s.reload("fn inc(x:u64)->u64{\nunknown(x)}").unwrap_err();
        assert!(err.contains("2:"), "{err}");
        let v = s.call(input(42)).unwrap();
        assert_eq!(v.version, 2);
        assert_eq!(v.values, [44]);
        assert_eq!(s.stats().checks, 2);
        assert_eq!(s.stats().generations, stats.generations * 2);
        assert_eq!(s.engine(), engine);
        eprintln!("{engine:?} n=1000 before={stats:?} after={:?}", s.stats());
    }
}

#[test]
fn isolation_budget_and_grants() {
    let src = r#"fn f(x:u64) {
        if x==0 { stdout(read_file("Cargo.toml")); }
        if x==1 { stdout(stdin_text());stderr(arg(0));status(7); }
        if x==2 { stdout(text("discard"));while true {} }
        if x==3 { stdout(stdin_text()); }
        if x==4 { assert!(false,"message"); }
    }"#;
    for engine in engines() {
        let mut s = Session::prepare(src, "f", engine).unwrap();
        let probe = ResourceProbe::default();
        let r = s
            .call(Call {
                grants: Grants::parse(&["--read".into(), "Cargo.toml".into()]).unwrap(),
                ..input(0)
            })
            .unwrap();
        assert!(r.stdout.contains("rustic-auto"));
        assert!(s.call(input(0)).unwrap_err().contains("read denied"));
        let r = s
            .call(Call {
                args: vec!["expected".into()],
                stdin: "private".into(),
                ..input(1)
            })
            .unwrap();
        assert_eq!(r.code, 7);
        assert_eq!(r.stderr, "expected");
        assert!(r.stdout.is_empty());
        assert!(s
            .call(Call {
                fuel: 100,
                probe: Some(probe.clone()),
                ..input(2)
            })
            .unwrap_err()
            .contains("S0403"));
        assert_eq!(probe.live(), 0);
        assert!(s.call(input(4)).unwrap_err().contains("message"));
        let r = s
            .call(Call {
                stdin: "fresh".into(),
                ..input(3)
            })
            .unwrap();
        assert_eq!(
            (r.stdout.as_str(), r.stderr.as_str(), r.code),
            ("fresh", "", 0)
        );
        assert!(s.call(input(3)).unwrap().stdout.is_empty());
    }
}

static API: HostDef = HostDef {
    structs: &[],
    fns: &[HostFnDef {
        name: "ask",
        params: &[ht(TY_U64)],
        ret: ht(TY_U64),
    }],
};
fn request(s: &mut Session) -> rustic_auto::Ticket {
    let Event::Host(req) = s.start(&[2], 10000).unwrap() else {
        panic!()
    };
    assert_eq!(req.arguments, [2]);
    assert_eq!(req.reply_slots, 1);
    req.ticket
}
#[test]
fn suspended_requests_are_exclusive_and_single_use() {
    let src = "fn f(x:u64)->u64 {ask(ask(x))+1}";
    for engine in engines() {
        let mut s = Session::with_host(src, "f", engine, &API).unwrap();
        let id = request(&mut s);
        assert!(s.stats().suspended);
        assert!(s.start(&[1], 10000).is_err());
        assert!(s.reload(src).is_err());
        s.cancel(id).unwrap();
        assert!(!s.stats().suspended);
        assert!(s.resume(id, &[1]).is_err());
        let next = request(&mut s);
        assert!(s.resume(id, &[1]).is_err());
        assert!(s.resume(next, &[]).is_err());
        let current = request(&mut s);
        let Event::Host(second) = s.resume(current, &[7]).unwrap() else {
            panic!()
        };
        assert_eq!(second.arguments, [7]);
        assert!(s.resume(current, &[99]).is_err());
        let Event::Done(out) = s.resume(second.ticket, &[41]).unwrap() else {
            panic!()
        };
        assert_eq!(out.values, [42]);
        assert!(s.resume(second.ticket, &[99]).is_err());
        assert_eq!(s.reload(src).unwrap(), 2);
        let _pending = request(&mut s);
        drop(s);
    }
}
#[cfg(not(feature = "bytecode"))]
#[test]
fn vm_unavailable_before_execution() {
    assert!(Session::prepare(
        "fn main(){stdout(text(\"bad\"));}",
        "main",
        Engine::Bytecode
    )
    .err()
    .unwrap()
    .contains("--features bytecode"));
}
#[cfg(feature = "bigint")]
#[test]
fn exact_resources_end_with_the_call() {
    for engine in engines() {
        let mut s = Session::prepare(
            "fn f(){stdout(big_text(big_add(big_parse(stdin_text()),big_from_u128(1u128))));}",
            "f",
            engine,
        )
        .unwrap();
        let probe = ResourceProbe::default();
        for v in [u128::MAX.to_string(), "bad".into(), "1".into()] {
            let r = s.call(Call {
                stdin: v.clone(),
                probe: Some(probe.clone()),
                ..Call::default()
            });
            assert_eq!(probe.live(), 0);
            match v.as_str() {
                "bad" => assert!(r.unwrap_err().contains("signed decimal")),
                "1" => assert_eq!(r.unwrap().stdout, "2"),
                _ => assert_eq!(r.unwrap().stdout, "340282366920938463463374607431768211456"),
            }
        }
    }
}
#[test]
#[ignore = "10,000 calls per engine"]
fn soak_session() {
    for engine in engines() {
        let mut s = Session::prepare("fn f(){stdout(arg(0));}", "f", engine).unwrap();
        let probe = ResourceProbe::default();
        for n in 0..10_000 {
            let expected = n.to_string();
            let r = s
                .call(Call {
                    args: vec![expected.clone()],
                    probe: Some(probe.clone()),
                    ..Call::default()
                })
                .unwrap();
            assert_eq!(r.stdout, expected);
            assert_eq!(probe.live(), 0);
        }
        assert_eq!(s.stats().checks, 1);
    }
}

#[test]
fn blocked_host_input_is_independent_of_other_sessions() {
    use std::io::Read;
    use std::os::unix::net::UnixStream;
    use std::sync::mpsc::channel;
    use std::time::Duration;

    let source = "fn f(x:u64)->u64{ask(x)}";
    for engine in engines() {
        let mut a = Session::with_host(source, "f", engine, &API).unwrap();
        let mut b = Session::with_host(source, "f", engine, &API).unwrap();
        let pending = request(&mut a);
        let (mut reader, writer) = UnixStream::pair().unwrap();
        let limit = Duration::from_secs(3);
        reader.set_read_timeout(Some(limit)).unwrap();
        let (tx, rx) = channel();
        let read = std::thread::spawn(move || {
            tx.send(()).unwrap();
            let mut byte = [0];
            reader.read(&mut byte).unwrap()
        });
        rx.recv_timeout(limit).unwrap();
        let independent = request(&mut b);
        assert!(b.resume(pending, &[1]).is_err());
        let Event::Done(reply) = b.resume(independent, &[42]).unwrap() else {
            panic!("expected completion");
        };
        assert_eq!(reply.values, [42]);
        a.cancel(pending).unwrap();
        assert!(!read.is_finished());
        drop(writer); // The application, not cancel(), releases its own blocked I/O.
        assert_eq!(read.join().unwrap(), 0);
        assert_eq!(a.reload(source).unwrap(), 2);
        let fresh = request(&mut a);
        assert!(a.resume(pending, &[9]).is_err());
        assert!(a.cancel(independent).is_err());
        a.cancel(fresh).unwrap();
        let _pending = request(&mut b);
        drop(b); // Sender disconnect must wake and join a suspended worker.
    }
}

#[test]
fn near_limits_and_rejected_reloads_preserve_the_active_entry() {
    let source = |n| {
        let mut s = "fn f()->u64{42}".to_owned();
        for i in 1..n {
            s.push_str(&format!("fn f{i}()->u64{{42}}"));
        }
        s
    };
    let nested = |n| format!("fn f()->u64{{{}42{}}}", "(".repeat(n), ")".repeat(n));
    for engine in engines() {
        let mut s = Session::prepare(&source(500), "f", engine).unwrap();
        assert!(s.reload(&source(rustic_script::CAP_FNS + 1)).is_err());
        assert_eq!(s.call(Call::default()).unwrap().values, [42]);
        assert_eq!(s.reload(&nested(28)).unwrap(), 2);
        assert!(s.reload(&nested(100)).is_err());
        assert!(s.reload(&" ".repeat((1 << 20) + 1)).is_err());
        let out = s.call(Call::default()).unwrap();
        assert_eq!((out.version, out.values), (2, vec![42]));
        assert_eq!(s.engine(), engine);
    }
}
