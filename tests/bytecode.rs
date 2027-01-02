#![cfg(feature = "bytecode")]

use rustic_script::{apis::TEST_API, bytecode::*, check::*, diag::*, platform::*, *};
use std::process::Command;

const FUEL: u64 = 100_000;
const API: HostDef = HostDef {
    structs: &[],
    fns: &[
        HostFnDef {
            name: "sample",
            params: &[ht(TY_U64)],
            ret: ht(TY_U64),
        },
        HostFnDef {
            name: "event",
            params: &[ht(TY_U64), ht(TY_BOOL)],
            ret: ht(TY_UNIT),
        },
    ],
};

#[derive(Default, Debug, PartialEq)]
struct Trace(Vec<(u16, Vec<u64>)>);

impl Platform for Trace {
    fn host_call(&mut self, id: u16, args: &[u64], ret: &mut [u64]) -> SrErr {
        self.0.push((id, args.to_vec()));
        if !ret.is_empty() {
            ret[0] = args[0] + 1;
        }
        SR_OK
    }
}

fn checked(src: &str, api: &HostDef) -> (Box<Mem>, Box<Chk>) {
    let mut m = Box::new(MEM_INIT);
    let mut c = Box::new(CHK_INIT);
    assert!(
        check_source(src, &mut m, &mut c, api),
        "check {:x} at {} in {src}",
        m.diags[0].code,
        m.diags[0].span.lo
    );
    (m, c)
}

fn native(name: &str, src: &str) -> (bool, String) {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let file = dir.join(format!("vm_{name}.rs"));
    let bin = dir.join(format!("vm_{name}"));
    std::fs::write(&file, src).unwrap();
    let out = Command::new("rustc")
        .args([
            "--edition=2021",
            "-C",
            "overflow-checks=yes",
            "-A",
            "warnings",
        ])
        .arg(&file)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let out = Command::new(bin).output().unwrap();
    (out.status.success(), String::from_utf8(out.stdout).unwrap())
}

const SHIMS: &str = r#"
fn sample(x:u64) -> u64 { println!("0 {x}"); x + 1 }
fn event(x:u64, ok:bool) { println!("1 {x} {}", ok as u64); }
"#;

// Each routine is checked and lowered just once. The same VM is reused for
// all entry arguments, including a successful call following a trap.
fn compare(name: &str, src: &str, cases: &[(u64, u16)]) {
    let (m, c) = checked(src, &API);
    let fi = fn_find_name(src, &m, &c, "demo");
    let mut code = vec![EMPTY; code_capacity(&m, &c)];
    let prog = compile(&m, &c, &API, &mut code).unwrap();
    let mut stack = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&prog, &mut stack);
    let mut ast = Box::new(INSTANCE_INIT);
    for &(arg, error) in cases {
        let mut a = Trace::default();
        let mut b = Trace::default();
        let status = call(src, &m, &c, &mut ast, &mut a, "demo", &[arg], FUEL);
        assert_eq!(status, vm.call(fi, &[arg], FUEL, &mut b));
        assert_eq!(a, b);
        assert_eq!(vm.trap.code, error);
        let mut output = String::new();
        for (id, args) in &b.0 {
            output.push_str(&id.to_string());
            for v in args {
                output.push_str(&format!(" {v}"));
            }
            output.push('\n');
        }
        if error == 0 {
            assert_eq!(status, SR_OK);
            assert_eq!(ast.result(), vm.result());
            output.push_str(&format!("result {}\n", vm.result()[0]));
        } else {
            assert_eq!(status, SR_E_TRAP);
            assert_eq!(ast.trap_code, error);
            assert_eq!(
                (ast.trap_lo, ast.trap_hi),
                (vm.trap.span.lo, vm.trap.span.hi)
            );
            if error == E_T_ASSERT {
                assert_eq!(vm.trap_msg, ast.trap_msg);
            }
            assert!(vm.result().is_empty());
        }
        let harness = format!(
            r#"{src}
            {SHIMS}
            fn main() {{ println!("result {{}}",demo({arg})); }}"#
        );
        assert_eq!(native(name, &harness), (error == 0, output));
    }
}

#[test]
fn arithmetic_branches_loops_and_returns() {
    compare(
        "loops",
        r#"
        const OFFSET: u64 = 7;
        fn fib(x: u64) -> u64 {
            if x < 2 { return x; }
            fib(x - 1) + fib(x - 2)
        }
        fn demo(x: u64) -> u64 {
            let mut s = OFFSET;
            for k in 0u64..=x {
                if k == 1 { continue; }
                if k > 8 { break; }
                s += fib(k);
            }
            let mut i: u64 = 0;
            while i < x { i += 1; if i % 2 == 0 { continue; } s ^= i; }
            loop { if s > 3 { break; } s += 1; }
            if (s & 1) == 1 { (s << 1) | 1 } else { s >> 1 }
        }
    "#,
        &[(0, 0), (3, 0), (10, 0)],
    );
}

#[test]
fn host_order_and_short_circuit() {
    compare(
        "order",
        r#"
        fn diff(a: u64, b: u64) -> u64 { b - a }
        fn demo(x: u64) -> u64 {
            let a = diff(sample(x), sample(x + 2));
            event(sample(a), x != 0 && sample(x) > 2);
            event(a, x == 0 || sample(7) == 8);
            sample(a) + sample(x)
        }
    "#,
        &[(0, 0), (2, 0), (42, 0)],
    );
}

#[test]
fn fixed_widths_and_float_bits() {
    compare(
        "floats",
        r#"
        fn demo(x: u64) -> u64 {
            let y = (x as u8).wrapping_add(2u8);
            let f = (y as f32 + 1.0000000596046448f32) * 0.125;
            event(f.to_bits() as u64, !f.is_nan());
            let a = f32::from_bits(f.to_bits());
            let b: i16 = -10;
            (a as f64 + (b + y as i16) as f64).to_bits()
        }
    "#,
        &[(0, 0), (255, 0)],
    );
}

#[test]
fn runtime_error_locations_and_reset() {
    compare(
        "traps",
        r#"
        fn demo(x: u64) -> u64 {
            event(x, true);
            assert!(x != 7, "seven");
            let n = 84 / x;
            if x > 10 { return x + u64::MAX; }
            sample(n)
        }
    "#,
        &[
            (0, E_T_ARITH),
            (2, 0),
            (7, E_T_ASSERT),
            (11, E_T_ARITH),
            (3, 0),
        ],
    );
}

#[test]
fn host_suspend_resume_and_failure() {
    let src = "fn demo(x: u64) -> u64 { event(x, true); sample(x) + sample(x + 1) }";
    let (m, c) = checked(src, &API);
    let mut buf = [EMPTY; 64];
    let prog = compile(&m, &c, &API, &mut buf).unwrap();
    let mut stack = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&prog, &mut stack);
    assert_eq!(vm.start(0, &[5], FUEL), RAN_HOST);
    assert_eq!(vm.request(), Some((1, &[5, 1][..], 0)));
    let fuel = vm.remaining();
    assert_eq!(vm.resume(&[]), RAN_HOST);
    assert!(vm.remaining() < fuel);
    assert_eq!(vm.request(), Some((0, &[5][..], 1)));
    assert_eq!(vm.resume(&[10]), RAN_HOST);
    assert_eq!(vm.request(), Some((0, &[6][..], 1)));
    assert_eq!(vm.resume(&[32]), RAN_DONE);
    assert_eq!(vm.result(), &[42]);
    assert!(vm.request().is_none());
    assert_eq!(vm.resume(&[]), RAN_TRAP);
    assert_eq!(vm.trap.code, E_T_HOST);
    assert_eq!(vm.start(0, &[5], FUEL), RAN_HOST);
    assert_eq!(vm.resume(&[1]), RAN_TRAP);
    assert_eq!(vm.trap.code, E_T_HOST);
    assert_eq!(vm.start(0, &[], FUEL), RAN_TRAP);
    assert_eq!(vm.start(99, &[], FUEL), RAN_TRAP);
    assert_eq!(vm.trap.code, E_T_NO_ENTRY);
    struct Fail(u32);
    impl Platform for Fail {
        fn host_call(&mut self, _: u16, _: &[u64], _: &mut [u64]) -> SrErr {
            self.0 += 1;
            SR_E_HOST
        }
    }
    let mut fail = Fail(0);
    assert_eq!(vm.call(0, &[5], FUEL, &mut fail), SR_E_HOST);
    assert_eq!(fail.0, 1);
    assert_eq!(vm.trap.code, E_T_HOST);
    assert!(vm.request().is_none());

    let mut ast = Box::new(INSTANCE_INIT);
    assert_eq!(
        call(src, &m, &c, &mut ast, &mut fail, "demo", &[5], FUEL),
        SR_E_HOST
    );
    assert_eq!(fail.0, 2);
    assert_eq!(ast.status, RAN_TRAP);
    assert_eq!(ast.trap_code, E_T_HOST);
    assert_eq!(
        (ast.trap_lo, ast.trap_hi),
        (vm.trap.span.lo, vm.trap.span.hi)
    );
    assert_eq!(
        &src[ast.trap_lo as usize..ast.trap_hi as usize],
        "event(x, true)"
    );
    let mut trace = Trace::default();
    assert_eq!(
        call(src, &m, &c, &mut ast, &mut trace, "demo", &[5], FUEL),
        SR_OK
    );
    assert_eq!(ast.trap_code, 0);
    assert_eq!(ast.result(), &[13]);
}

#[test]
fn budget_and_call_depth() {
    let src = "fn spin() { loop {} } fn f(n:u64) -> u64 { if n == 0 { 0 } else { f(n-1) } }";
    let (m, c) = checked(src, &EMPTY_API);
    let mut code = [EMPTY; 64];
    let prog = compile(&m, &c, &EMPTY_API, &mut code).unwrap();
    let mut stack = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&prog, &mut stack);
    for budget in [0, 1, 1000] {
        assert_eq!(vm.start(0, &[], budget), RAN_TRAP);
        assert_eq!(vm.trap.code, E_T_FUEL);
        assert_eq!(vm.remaining(), 0);
    }
    let mut ast = Box::new(INSTANCE_INIT);
    for arg in [CALL_DEPTH_MAX as u64, CALL_DEPTH_MAX as u64 + 1] {
        let status = machine::start(&m, &c, &mut ast, 1, &[arg], FUEL);
        assert_eq!(status, vm.start(1, &[arg], FUEL));
        if arg == CALL_DEPTH_MAX as u64 {
            assert_eq!(vm.result(), &[0]);
        } else {
            assert_eq!(vm.trap.code, E_T_STACK);
            assert_eq!(vm.trap.code, ast.trap_code);
        }
    }
}

#[test]
fn code_and_dynamic_stack_capacity() {
    // At depth 34, the 500-slot frame exhausts the shared frame arena.
    let mut src = String::from("fn recurse(x: u64) -> u64 {");
    for i in 0..499 {
        src.push_str(&format!("let a{i} = x;"));
    }
    src.push_str("recurse(x) }");
    let (m, c) = checked(&src, &EMPTY_API);
    let mut small = [EMPTY; 1];
    let error = compile(&m, &c, &EMPTY_API, &mut small).err().unwrap();
    assert!(error.reason.contains("capacity") && error.lo < error.hi);
    let mut large = vec![EMPTY; 2048];
    let prog = compile(&m, &c, &EMPTY_API, &mut large).unwrap();
    let mut stack = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&prog, &mut stack);
    assert_eq!(vm.start(0, &[1], FUEL), RAN_TRAP);
    assert_eq!(vm.trap.code, E_T_STACK);
    assert!(vm.remaining() > FUEL - 40_000);
}

#[test]
fn value_stack_capacity() {
    // Many live arguments across recursive calls, with small enough frames.
    let mut src = String::from("fn collect(");
    for i in 0..48 {
        src.push_str(&format!("a{i}:u64,"));
    }
    src.push_str("last:u64)->u64 {last} fn rec()->u64 {collect(");
    src.push_str(&"1,".repeat(48));
    src.push_str("rec())}");
    let (m, c) = checked(&src, &EMPTY_API);
    let mut code = [EMPTY; 128];
    let prog = compile(&m, &c, &EMPTY_API, &mut code).unwrap();
    let mut stack = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&prog, &mut stack);
    assert_eq!(vm.start(1, &[], FUEL), RAN_TRAP);
    assert_eq!(vm.trap.code, E_T_STACK);
    assert!(vm.remaining() > FUEL - 2400);
}

#[test]
fn benchmark_corpus_matches_native_and_both_engines() {
    for name in ["compute", "decisions", "host"] {
        let file = format!("tests/data/{name}.rs");
        let src = std::fs::read_to_string(&file).unwrap();
        let (m, c) = checked(&src, &TEST_API);
        let mut code = [EMPTY; 512];
        let prog = compile(&m, &c, &TEST_API, &mut code).unwrap();
        let mut stack = Box::new(STACKS_INIT);
        let mut vm = Vm::new(&prog, &mut stack);
        let mut ast = Box::new(INSTANCE_INIT);
        let mut a = Trace::default();
        let mut b = Trace::default();
        let fi = fn_find_name(&src, &m, &c, "main");
        assert_eq!(
            call(&src, &m, &c, &mut ast, &mut a, "main", &[], FUEL),
            SR_OK
        );
        assert_eq!(vm.call(fi, &[], FUEL, &mut b), SR_OK);
        assert_eq!(a, b);
        let (ok, out) = native(
            name,
            &format!(
                r#"{src}
            fn print_u64(x:u64) {{println!("{{x}}")}}
            fn print_bool(x:bool) {{println!("{{x}}")}}"#
            ),
        );
        assert!(ok);
        for engine in ["ast", "bytecode"] {
            let got = Command::new(env!("CARGO_BIN_EXE_rustic-script"))
                .args(["run", &file, "--engine", engine])
                .output()
                .unwrap();
            assert!(got.status.success());
            assert_eq!(String::from_utf8(got.stdout).unwrap(), out);
        }
    }
}

#[test]
fn unsupported_before_any_effect() {
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let file = dir.join("vm_unsupported.rs");
    std::fs::write(
        &file,
        "fn main() { print_u64(42); }\nfn unused() { [0u64;2049]; }",
    )
    .unwrap();
    for cmd in ["run", "bench"] {
        let out = Command::new(env!("CARGO_BIN_EXE_rustic-script"))
            .args([cmd, "--engine", "bytecode"])
            .arg(&file)
            .arg("test")
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.code(), Some(1));
        assert!(err.contains("stack effect") && err.contains(":2:"), "{err}");
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn nested_for_and_inferred_locals() {
    compare(
        "nested",
        r#"
        fn demo(x:u64) -> u64 {
            let mut n = 0;
            for k in 254u8..=255 {
                for j in 0u64..x {
                    if j == 1 { continue; }
                    if j == 2 { break; }
                    n += 1;
                    if j == x - 1 { return n as u64 + k as u64; }
                }
            }
            n as u64
        }"#,
        &[(0, 0), (1, 0), (6, 0)],
    );
}

#[test]
fn rejects_bad_slot_and_type() {
    let src = "fn identity(x:u64) -> u64 { x }";
    let (m, mut c) = checked(src, &EMPTY_API);
    let load = m.nodes[..m.node_n]
        .iter()
        .position(|n| n.kind == ast::N_NAME)
        .unwrap();
    let mut code = [EMPTY; 16];
    let slot = c.res[load];
    c.res[load] = FRAME_MAX + 1;
    let err = compile(&m, &c, &EMPTY_API, &mut code).err().unwrap();
    assert_eq!(&src[err.lo as usize..err.hi as usize], "x");
    c.res[load] = slot;
    c.ty[load] = TY_BOOL;
    assert!(compile(&m, &c, &EMPTY_API, &mut code).is_err());
}

#[test]
fn cli_rejects_bad_selection() {
    for flags in [
        &["--engine"][..],
        &["--engine=vm"],
        &["--engine", "ast", "--engine=bytecode"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_rustic-script"))
            .args(["run", "tests/data/host.rs", "test"])
            .args(flags)
            .output()
            .unwrap();
        assert_eq!(out.status.code(), Some(2));
        assert!(out.stdout.is_empty());
    }
}

#[test]
fn aggregate_places_match_and_reborrows() {
    compare(
        "places",
        r#"
        #[derive(Copy, Clone)]
        struct Pair { a: u64, b: u64 }
        #[derive(Copy, Clone)]
        enum Choice { First, Last }
        fn sum(v: &Pair) -> u64 { v.a + v.b }
        fn edit(v: &mut Pair) -> u64 {
            let old = sum(v);
            v.a += 2;
            (*v).b = old;
            sum(v)
        }
        fn update(a: &mut [Pair; 2], i: usize) -> Pair {
            let n = edit(&mut a[i]);
            event(n, n > 3);
            a[i]
        }
        fn demo(x:u64) -> u64 {
            let p = Pair { b: sample(20), a: sample(10) };
            let mut a = [p; 2];
            a[1].b += 3;
            let k = match x { 0 | 2 => Choice::First, _ => Choice::Last };
            let r = update(&mut a, x as usize);
            match k { Choice::First => r.b, Choice::Last => r.a + r.b }
        }"#,
        &[(0, 0), (1, 0), (2, E_T_OOB), (0, 0)],
    );
}

#[test]
fn point_and_recycled_compiler_storage() {
    let source = include_str!("../examples/demo.rs");
    let (mut mem, mut chk) = checked(source, &EMPTY_API);
    let entry = fn_find_name(source, &mem, &chk, "demo");
    let mut ast = Box::new(INSTANCE_INIT);
    assert_eq!(
        call(
            source,
            &mem,
            &chk,
            &mut ast,
            &mut Trace::default(),
            "demo",
            &[],
            FUEL
        ),
        SR_OK
    );
    assert_eq!(ast.result(), &[42]);
    let mut code = [EMPTY; 256];
    let program = compile(&mem, &chk, &EMPTY_API, &mut code).unwrap();
    // Reusing the same compiler pools must not invalidate previously compiled code.
    assert!(check_source(
        "fn other() -> u64 { 999 }",
        &mut mem,
        &mut chk,
        &EMPTY_API
    ));
    drop((mem, chk));
    let mut stacks = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&program, &mut stacks);
    assert_eq!(vm.start(entry, &[], FUEL), RAN_DONE);
    assert_eq!(vm.result(), ast.result());
    assert_eq!(native("point", source), (true, String::new()));
}

#[test]
fn detached_strings_and_trap_spans() {
    let source = r#"fn main() { print_str("hello"); assert!(false, "stop"); }"#;
    let (mem, chk) = checked(source, &TEST_API);
    let mut code = [EMPTY; 64];
    let mut entries = vec![STR_NONE; chk.str_n];
    let mut bytes = vec![0; chk.pool_n];
    assert!(Strings::copy_from(&chk, &mut entries, &mut []).is_none());
    let strings = Strings::copy_from(&chk, &mut entries, &mut bytes).unwrap();
    let program = compile(&mem, &chk, &TEST_API, &mut code).unwrap();
    drop((mem, chk));
    let mut stacks = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&program, &mut stacks);
    assert_eq!(vm.start(0, &[], FUEL), RAN_HOST);
    let (id, args, count) = vm.request().unwrap();
    assert_eq!((id, count), (5, 0));
    assert_eq!(strings.str_bytes(args[0] as u32), Some(b"hello".as_slice()));
    assert_eq!(vm.resume(&[]), RAN_TRAP);
    assert_eq!(vm.trap.code, E_T_ASSERT);
    assert_eq!(strings.str_bytes(vm.trap_msg), Some(b"stop".as_slice()));
    let span = vm.trap.span;
    assert!(source[span.lo as usize..span.hi as usize].starts_with("assert!"));
}

#[test]
fn aggregate_host_abi_and_invalid_slots() {
    use rustic_script::apis::HVAC_API;
    let src = r#"
        fn main() {
            let r = relays("fan");
            relays_set("fan", r.on);
        }
        fn use_ref(x:&mut u64){ *x=7; }
    "#;
    let (m, c) = checked(src, &HVAC_API);
    let mut code = [EMPTY; 128];
    let prog = compile(&m, &c, &HVAC_API, &mut code).unwrap();
    let mut stack = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&prog, &mut stack);
    for ret in [&[1, 0][..], &[0, 2, 1, 1, 10, 1], &[0, 1, 0, 1, 10, 99]] {
        assert_eq!(vm.start(0, &[], FUEL), RAN_HOST);
        assert_eq!(vm.resume(ret), RAN_TRAP);
        assert_eq!(vm.trap.code, E_T_HOST);
        assert!(vm.request().is_none());
    }
    assert_eq!(vm.start(0, &[], FUEL), RAN_HOST);
    assert_eq!(vm.request(), Some((2, &[0][..], 6)));
    assert_eq!(vm.resume(&[1, 0, 1, 0, 10, 1]), RAN_HOST);
    assert_eq!(vm.request(), Some((3, &[0, 1, 0, 1, 0][..], 0)));
    assert_eq!(vm.resume(&[]), RAN_DONE);
    // A caller cannot turn a raw host-provided number into a script reference.
    assert_eq!(vm.start(1, &[0], FUEL), RAN_TRAP);
    assert_eq!(vm.trap.code, E_T_HOST);
}

#[test]
fn cli_examples() {
    for engine in ["ast", "bytecode"] {
        for (path, api, expected) in [
            ("examples/demo.rs", "none", ""),
            (
                "tests/data/hvac.rs",
                "hvac",
                "tick returned [3, 0, 1], host calls 4\n",
            ),
        ] {
            let out = Command::new(env!("CARGO_BIN_EXE_rustic-script"))
                .args(["run", path, api, "--engine", engine])
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{}",
                String::from_utf8_lossy(&out.stderr)
            );
            assert_eq!(String::from_utf8(out.stdout).unwrap(), expected);
        }
    }
}

#[path = "support/hvac.rs"]
mod hvac;

#[test]
fn large_arrays_use_flattened_parameter_width() {
    let source = r#"
        const ALL: [u64; 512] = [7u64; 512];
        fn id(a: [u64; 512]) -> [u64; 512] { a }
        fn main() {
            let a = id(ALL);
            assert!(a[511] == 7, "last");
        }
    "#;
    let (m, c) = checked(source, &EMPTY_API);
    let mut code = vec![EMPTY; code_capacity(&m, &c)];
    let prog = compile(&m, &c, &EMPTY_API, &mut code).unwrap();
    let mut stack = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&prog, &mut stack);
    let mut ast = Box::new(INSTANCE_INIT);
    assert_eq!(
        call(
            source,
            &m,
            &c,
            &mut ast,
            &mut Trace::default(),
            "main",
            &[],
            FUEL
        ),
        SR_OK
    );
    assert_eq!(
        vm.start(fn_find_name(source, &m, &c, "main"), &[], FUEL),
        RAN_DONE
    );
    assert_eq!(native("large_array", source), (true, String::new()));
}

#[test]
fn benchmark_entry_and_event_counts() {
    for engine in ["ast", "bytecode"] {
        for (name, api, calls) in [
            ("compute", "none", 0),
            ("decisions", "none", 0),
            ("host", "test", 9),
            ("hvac", "hvac", 4),
        ] {
            let result = Command::new(env!("CARGO_BIN_EXE_rustic-script"))
                .args([
                    "bench",
                    &format!("tests/data/{name}.rs"),
                    api,
                    "3",
                    "--engine",
                    engine,
                ])
                .output()
                .unwrap();
            assert!(
                result.status.success(),
                "{}",
                String::from_utf8_lossy(&result.stderr)
            );
            let out = String::from_utf8(result.stdout).unwrap();
            assert!(out.contains("iterations=3 "));
            assert!(out.contains(&format!("host calls total: {}\n", 104 * calls)));
            assert_eq!(out.contains("generation_ns="), engine == "bytecode");
        }
    }
}

#[test]
fn immediate_rhs_preserves_all_bits_overflow_and_budget() {
    let src = "fn demo(x:u64) -> u64 { x + 0x8000000000000001u64 }";
    compare("immediate", src, &[(1, 0), (1 << 63, E_T_ARITH), (42, 0)]);
    let (mem, chk) = checked(src, &EMPTY_API);
    let mut code = [EMPTY; 8];
    let prog = compile(&mem, &chk, &EMPTY_API, &mut code).unwrap();
    // Load x, checked add with a literal, return. The parameter descriptor
    // consumes buffer space but never any execution budget.
    assert_eq!(prog.len(), 3);
    let mut stack = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&prog, &mut stack);
    assert_eq!(vm.start(0, &[1], 2), RAN_TRAP);
    assert_eq!(vm.trap.code, E_T_FUEL);
    assert_eq!(vm.start(0, &[1], 3), RAN_DONE);
    assert_eq!(vm.remaining(), 0);
    assert_eq!(vm.result(), &[0x8000000000000002]);
}

#[test]
fn resize_and_reuse_after_failed_lowering() {
    let large = r#"
        const A:[u64;512]=[42;512];
        fn take(a:[u64;512])->u64 { a[511] }
        fn main() { print_u64(take(A)); }
    "#;
    let (mut m, mut c) = checked(large, &TEST_API);
    let mut code = vec![EMPTY; initial_capacity(&m, &c)];
    let error = compile(&m, &c, &TEST_API, &mut code).err().unwrap();
    assert!(error.out_of_space() && error.lo < error.hi);
    code.resize(code_capacity(&m, &c), EMPTY);
    let mut stack = Box::new(STACKS_INIT);
    let mut host = Trace::default();
    for (source, api) in [
        (large, &TEST_API),
        ("fn f(b:bool)->bool{!b}", &EMPTY_API),
        ("fn bad(){let x:bool = 5;}", &EMPTY_API),
        ("fn f(x:u32)->u32{let p=&x; p+1}", &EMPTY_API),
        (large, &TEST_API),
    ] {
        if !check_source(source, &mut m, &mut c, api) {
            assert!(source.contains("bad"));
            assert!(compile(&m, &c, api, &mut code).is_err());
            continue;
        }
        let p = compile(&m, &c, api, &mut code).unwrap();
        let mut vm = Vm::new(&p, &mut stack);
        if source == large {
            assert_eq!(vm.call(1, &[], FUEL, &mut host), SR_OK);
        } else {
            assert_eq!(vm.start(1, &[], FUEL), RAN_TRAP);
            assert_eq!(vm.trap.code, E_T_NO_ENTRY);
            if source.contains("bool") {
                assert_eq!(vm.start(0, &[2], FUEL), RAN_TRAP);
                assert_eq!(vm.start(0, &[1], FUEL), RAN_DONE);
                assert_eq!(vm.result(), &[0]);
            } else {
                assert_eq!(vm.start(0, &[41], FUEL), RAN_DONE);
                assert_eq!(vm.result(), &[42]);
            }
        }
    }
    assert_eq!(host.0, [(1, vec![42]), (1, vec![42])]);
    let path = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("vm_resize.rs");
    std::fs::write(&path, large).unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_rustic-script"))
        .arg("run")
        .arg(path)
        .args(["test", "--engine", "bytecode"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(out.stdout, b"42\n");
}

#[test]
fn tuple_abi_and_projections() {
    let src = include_str!("data/tuples.rs");
    let (m, c) = checked(src, &EMPTY_API);
    let mut code = vec![EMPTY; code_capacity(&m, &c)];
    let p = compile(&m, &c, &EMPTY_API, &mut code).unwrap();
    let mut stack = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&p, &mut stack);
    assert_eq!(vm.start(0, &[2, 0, 37, 40], FUEL), RAN_DONE);
    assert_eq!(vm.result(), &[0, 37, 40, 2]);
    for invalid in [&[2, 2, 37, 40][..], &[256, 0, 37, 40], &[2, 0, 37]] {
        assert_eq!(vm.start(0, invalid, FUEL), RAN_TRAP);
        assert_eq!(vm.trap.code, E_T_HOST);
    }
    assert_eq!(vm.start(1, &[], FUEL), RAN_DONE);
    assert_eq!(
        machine::start(&m, &c, &mut Box::new(INSTANCE_INIT), 1, &[], FUEL),
        RAN_DONE
    );
    assert_eq!(native("tuples", src), (true, String::new()));
    compare(
        "tuple_order",
        r#"
        fn pair(x:u64)->(u64,u64) { (sample(x),sample(x+1)) }
        fn demo(x:u64)->u64 {
            let (mut a,b)=pair(x);
            a+=b;
            event(a, b>a);
            a
        }
    "#,
        &[(0, 0), (7, 0)],
    );
}

#[test]
fn slice_windows_and_host_effects() {
    compare(
        "slice_windows",
        r#"
        fn window(s:&[u64], lo:usize, end:usize)->&[u64] { &s[lo..end] }
        fn step(s:&mut [u64]) { s[1] += 1; }
        fn demo(x:u64)->u64 {
            let mut a=[10u64,20,30,40];
            step(&mut a);
            event(x,true);
            let hi=if x==5 { 6usize } else { 4usize };
            let lo=if x==5 { 0usize } else { x as usize };
            let w=window(&a,lo,hi);
            event(w.len() as u64,false);
            if w.len()==0 { 0 } else { sample(w[0]) }
        }
    "#,
        &[(1, 0), (4, 0), (5, E_T_OOB), (6, E_T_OOB), (0, 0)],
    );
    let src = include_str!("data/slices.rs");
    let (m, c) = checked(src, &EMPTY_API);
    let mut code = vec![EMPTY; code_capacity(&m, &c)];
    let p = compile(&m, &c, &EMPTY_API, &mut code).unwrap();
    let mut stack = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&p, &mut stack);
    for addr in [0, POOL_TAG, u64::MAX] {
        assert_eq!(vm.start(0, &[addr, 2], FUEL), RAN_TRAP);
        assert_eq!(vm.trap.code, E_T_HOST);
    }
    assert_eq!(vm.start(2, &[], FUEL), RAN_DONE);
    assert_eq!(
        machine::start(&m, &c, &mut Box::new(INSTANCE_INIT), 2, &[], FUEL),
        RAN_DONE
    );
    assert_eq!(native("slice_case", src), (true, String::new()));
}

#[test]
fn detached_byte_slices() {
    let src = r#"fn demo()->u8 {
        let s="abcdefghijk".as_bytes();
        let x=&s[7..10];
        x[1] + b"\n"[0]
    }"#;
    let (m, c) = checked(src, &EMPTY_API);
    let mut code = vec![EMPTY; code_capacity(&m, &c)];
    let p = compile(&m, &c, &EMPTY_API, &mut code).unwrap();
    drop((m, c));
    let mut buf = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&p, &mut buf);
    assert_eq!(vm.start(0, &[], FUEL), RAN_DONE);
    assert_eq!(vm.result(), &[115]);
}

#[path = "support/wide.rs"]
mod wide;

#[test]
fn detached_telemetry_after_compiling_second_program() {
    use std::fmt::Write;
    let src = include_str!("data/telemetry.rs");
    let (mut m, mut c) = checked(src, &EMPTY_API);
    let mut code = vec![EMPTY; code_capacity(&m, &c)];
    let p = compile(&m, &c, &EMPTY_API, &mut code).unwrap();
    let fi = fn_find_name(src, &m, &c, "measure");
    let mut ast = Box::new(INSTANCE_INIT);
    let mut transcript = String::new();
    let mut native_src = format!("mod telemetry {{ {src} pub fn run() {{");
    let mut reference = Vec::new();
    let mut host = Trace::default();
    for (lo, hi) in [(0, 5), (5, 5), (0, 1), (1, 3), (3, 5), (0, 0)] {
        let args = [0, u64::MAX, 8, 0, 4, lo, hi];
        assert_eq!(
            call(src, &m, &c, &mut ast, &mut host, "measure", &args, FUEL),
            SR_OK
        );
        let [a, b, n] = ast.result() else { panic!() };
        if (lo, hi) == (0, 5) {
            assert_eq!((*a, *b, *n), (11, 1, 3));
        }
        reference.push((args, [*a, *b, *n]));
        writeln!(transcript, "{a} {b} {n}").unwrap();
        writeln!(
            native_src,
            r#"let (sum,n)=measure([0,u64::MAX,8,0,4],{lo},{hi});
            println!("{{}} {{}} {{}}",sum as u64,(sum>>64) as u64,n);"#
        )
        .unwrap();
    }
    native_src.push_str("main(); } } fn main(){telemetry::run();}");
    assert_eq!(native("telemetry", &native_src), (true, transcript));
    assert!(host.0.is_empty());
    let other = include_str!("../examples/demo.rs");
    assert!(check_source(other, &mut m, &mut c, &EMPTY_API));
    let mut code2 = vec![EMPTY; code_capacity(&m, &c)];
    let demo = fn_find_name(other, &m, &c, "demo");
    let p2 = compile(&m, &c, &EMPTY_API, &mut code2).unwrap();
    drop((m, c, ast));
    let mut stack = Box::new(STACKS_INIT);
    let mut stack2 = Box::new(STACKS_INIT);
    let mut second = Vm::new(&p, &mut stack2);
    for (args, value) in reference {
        let mut point = Vm::new(&p2, &mut stack);
        assert_eq!(point.start(demo, &[], FUEL), RAN_DONE);
        assert_eq!(point.result(), &[42]);
        let mut vm = Vm::new(&p, &mut stack);
        assert_eq!(vm.start(fi, &args, FUEL), RAN_DONE);
        assert_eq!(second.start(fi, &args, FUEL), RAN_DONE);
        assert_eq!(vm.result(), value);
        assert_eq!(second.result(), value);
    }
}

#[test]
fn jumps_past_64k_records_and_absolute_code_limit() {
    // A small source can copy many slots from a single named constant.
    let script = |n: usize| {
        format!(
        "const A:[u64;512]=[7;512]; fn f(left:bool)->u128 {{ if left {{ {} u128::MAX }} else {{ 9u128 }} }}",
        "A;".repeat(n)
    )
    };
    let (mut m, mut c) = checked(&script(257), &EMPTY_API);
    let mut code = vec![EMPTY; code_capacity(&m, &c)];
    assert_eq!(code.len(), 131584);
    let err = compile(&m, &c, &EMPTY_API, &mut code).err().unwrap();
    assert!(err.out_of_space() && err.hi > err.lo);
    assert!(check_source(&script(130), &mut m, &mut c, &EMPTY_API));
    let p = compile(&m, &c, &EMPTY_API, &mut code).unwrap();
    assert!(p.len() > u16::MAX as usize);
    let mut stacks = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&p, &mut stacks);
    for left in [0, 1] {
        assert_eq!(vm.start(0, &[left], FUEL), RAN_DONE);
        assert_eq!(
            vm.result(),
            if left == 0 {
                [9, 0]
            } else {
                [u64::MAX, u64::MAX]
            }
        );
    }
}

#[test]
fn retry_counts_implicit_loads_in_shorthand_fields() {
    let source = format!(
        "#[derive(Clone, Copy)] struct P {{ a:u64,b:u64,c:u64,d:u64 }}
         fn demo(x:u64)->u64 {{
             let a=x; let b=a; let c=b; let d=c;
             {} P{{a,b,c,d}}.d
         }}",
        "let _=P{a,b,c,d};".repeat(16)
    );
    let (m, c) = checked(&source, &EMPTY_API);
    let mut code = vec![EMPTY; initial_capacity(&m, &c)];
    let err = compile(&m, &c, &EMPTY_API, &mut code).err().unwrap();
    assert!(err.out_of_space());
    compare("implicit_loads", &source, &[(42, 0), (u64::MAX, 0)]);
}
