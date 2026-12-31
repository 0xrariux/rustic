//! Direct execution, source compatibility and failure boundaries for M5.
use rustic_script::{check::*, diag::*, machine, platform::*, *};
use std::path::Path;
use std::process::{Command, Output};

const COMMON: &str = include_str!("../examples/errors.rs");
const FUEL: u64 = 100_000;

fn checked(src: &str, api: &HostDef) -> (Box<Mem>, Box<Chk>) {
    let mut m = Box::new(MEM_INIT);
    let mut c = Box::new(CHK_INIT);
    assert!(
        check_source(src, &mut m, &mut c, api),
        "S{:04X} at {} in {src}",
        m.diags[0].code,
        m.diags[0].span.lo
    );
    (m, c)
}

fn engines() -> &'static [&'static str] {
    if cfg!(feature = "bytecode") {
        &["ast", "bytecode"]
    } else {
        &["ast"]
    }
}

fn run(path: &Path, engine: &str) -> Output {
    let mut cli = Command::new(env!("CARGO_BIN_EXE_rustic-script"));
    cli.arg("run").arg(path).arg("test");
    if cfg!(feature = "bytecode") {
        cli.args(["--engine", engine]);
    }
    cli.output().unwrap()
}

fn rustc(path: &Path, exe: &Path, metadata: bool) -> Output {
    let mut cmd = Command::new("rustc");
    cmd.args([
        "--edition=2021",
        "-C",
        "overflow-checks=yes",
        "-A",
        "warnings",
    ]);
    if metadata {
        cmd.arg("--emit=metadata");
    }
    cmd.arg(path).arg("-o").arg(exe).output().unwrap()
}

#[test]
fn same_file_seven_reports() {
    let path = Path::new("examples/errors.rs");
    assert_eq!(std::fs::read_to_string(path).unwrap(), COMMON);
    for engine in engines() {
        let out = run(path, engine);
        assert!(
            out.status.success(),
            "{engine}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    let bin = Path::new(env!("CARGO_TARGET_TMPDIR")).join("reports");
    let out = rustc(path, &bin, false);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(Command::new(bin).status().unwrap().success());
    let out = Command::new(env!("CARGO_BIN_EXE_rustic-script"))
        .arg("emit")
        .arg(path)
        .arg("boot")
        .output()
        .unwrap();
    assert!(!out.status.success() && out.stdout.is_empty());
    assert!(String::from_utf8_lossy(&out.stderr).contains("bootstrap subset"));
}

// An effect in main precedes every faulty function, including unused ones.
// A static error must prevent the whole program from starting.
fn rejection(case: &str, item: &str, code: u16, native: &str) {
    let src = format!("fn main() {{ print_u64(42); }}\n{item}\n");
    let mut m = Box::new(MEM_INIT);
    let mut c = Box::new(CHK_INIT);
    assert!(
        !check_source(&src, &mut m, &mut c, &apis::TEST_API),
        "{case} unexpectedly checked"
    );
    let d = m.diags[0];
    assert_eq!(d.code, code, "{case} at {}", d.span.lo);
    assert!(d.span.lo > 0 && d.span.hi as usize <= src.len(), "{case}");
    let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let file = dir.join(format!("reject_m5_{case}.rs"));
    std::fs::write(&file, &src).unwrap();
    for engine in engines() {
        let out = run(&file, engine);
        assert!(
            !out.status.success() && out.stdout.is_empty(),
            "{case}: {engine}"
        );
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains(&format!("error[S{code:04X}]")) && err.contains(".rs:"),
            "{case}: {err}"
        );
    }
    if native == "dialect-cap" {
        return;
    }
    std::fs::write(
        &file,
        format!("{src}fn print_u64(x:u64) {{println!(\"{{x}}\");}}"),
    )
    .unwrap();
    let out = rustc(&file, &file.with_extension("rmeta"), true);
    let err = String::from_utf8_lossy(&out.stderr);
    if native == "valid" {
        assert!(out.status.success(), "{case}: {err}");
    } else {
        assert!(
            !out.status.success() && err.contains(native),
            "{case}: {err}"
        );
    }
}

#[test]
fn independent_static_rejections_have_no_effects() {
    for (name,item,code,native) in [
        ("missing","fn f(x:Option<u64>)->u64 {match x {Some(n)=>n}}", E_NOT_EXHAUSTIVE,"E0004"),
        ("restricted","fn f(x:Option<u64>)->u64 {match x {Some(0)=>1,None=>2}}",E_NOT_EXHAUSTIVE,"E0004"),
        ("nested","fn f(x:Result<Option<u64>,bool>)->u64 {match x {Ok(Some(_))=>1,Err(_)=>2}}",E_NOT_EXHAUSTIVE,"E0004"),
        ("arity","#[derive(Copy,Clone)] enum E{A(u64,u128)} fn f()->E {E::A(2)}",E_ARG_COUNT,"E0061"),
        ("decompose","#[derive(Copy,Clone)] enum E{A(u64,u128)} fn f(x:E){match x {E::A(a)=>()}}",E_ARG_COUNT,"E0023"),
        ("bad_some","fn f(){let x=Some();}",E_ARG_COUNT,"E0061"),
        ("unknown","fn f(){let x=None;}",E_INFER_VARIANT,"E0282"),
        ("err_unknown","fn f(){let x=Err(1u8);}",E_INFER_VARIANT,"E0282"),
        ("wrong_return","fn f(x: Option<u64>) {let n=x?;}",E_TRY_TYPE,"E0277"),
        ("family","fn f(x:Option<u64>)->Result<u64,bool>{Ok(x?)}",E_TRY_TYPE,"E0277"),
        ("operand","fn f()->Option<u64>{Some(5u64?)}",E_TRY_TYPE,"E0277"),
        ("different","#[derive(Copy,Clone)] enum A{X} #[derive(Copy,Clone)] enum B{X} fn f(x:Result<u64,A>)->Result<u64,B>{Ok(x?)}",E_TRY_ERROR,"E0277"),
        ("conflict","fn f()->Option<u64>{ let mut x=1u64; let p=&x; let q=&mut x; *q=2; Some(*p) }",E_BORROW_CONFLICT,"E0502"),
        ("nominal","#[derive(Copy,Clone)] enum A{V(u64)} #[derive(Copy,Clone)] enum B{V(u64)} fn f(x:A){match x { B::V(v)=>() }}",E_PATTERN_TYPE,"E0308"),
        ("typed","fn f()->Option<u64>{Some(true)}",E_TYPE_MISMATCH,"E0308"),
        ("scope","fn f(x:Option<u64>)->u64{match x {Some(n)=>n,None=>n}}",E_UNDEFINED,"E0425"),
        ("duplicate","#[derive(Copy,Clone)] enum A{V(u64,u64)} fn f(x:A){match x {A::V(a,a)=>()}}",E_DUP_NAME,"E0416"),
        ("cycle","#[derive(Copy,Clone)] enum A{V(Option<A>)}",E_RECURSIVE_STRUCT,"E0072"),
        ("indirect","#[derive(Copy,Clone)] enum A{V(B)} #[derive(Copy,Clone)] struct B{a:A}",E_RECURSIVE_STRUCT,"E0072"),
    ] { rejection(name,item,code,native); }
}

#[test]
fn rust_extensions_and_fixed_limits_are_explicit() {
    for (name,item,code) in [
        ("diverging","fn f()->Option<u32>{let v = Some(return None); None}",E_INFER_VARIANT),
        ("associated_pattern","fn f(n:u128)->bool {match n {u128::MAX=>true,_=>false}}",E_PATTERN_TYPE),
        ("range_pattern","fn f(n:i128)->bool {match n {-1..=0=>true,_=>false}}",E_EXPECTED_TOKEN),
        ("guard","fn f(x:Option<u64>)->u64{match x{ Some(n) if n==0=>n, _=>5 }}",E_EXPECTED_TOKEN),
        ("named","#[derive(Copy,Clone)] enum E{A{n:u64}}",E_ENUM_PAYLOAD),
        ("from","fn f(x:Result<u64,u8>)->Result<u64,u64>{Ok(x?)}",E_TRY_ERROR),
        ("alternatives","#[derive(Copy,Clone)] enum E{A(u64),B(u64)} fn f(e:E)->u64{match e{E::A(n)|E::B(n)=>n}}",E_PATTERN_FORM),
        ("product","#[derive(Copy,Clone)] enum E{A(bool,u64)} fn f(e:E)->u64{match e{E::A(true,n)=>n,E::A(false,n)=>n}}",E_PATTERN_FORM),
        ("borrowed","fn f(x:&u64){let a:Option<&u64>=Some(x);}",E_ENUM_PAYLOAD),
        ("frame","#[derive(Copy,Clone)] enum E{A([u64;1024])}",E_FRAME_TOO_BIG),
    ] {rejection(name,item,code,"valid");}
    let mut types = String::new();
    for i in 0..=CAP_ENUMS {
        types.push_str(&format!("#[derive(Copy,Clone)] enum E{i}{{A}}\n"));
    }
    rejection("too_many", &types, E_TOO_MANY_ITEMS, "dialect-cap");
    rejection(
        "deep",
        &format!(
            "fn f(x: Option<u64>)->Option<u64>{{Some(x{})}}",
            "?".repeat(65)
        ),
        E_TOO_DEEP,
        "dialect-cap",
    );
}

// Same two signatures as the earlier VM suspension tests. Only the host's
// reply changes between the two runs, never the source or the interface.
const IO: HostDef = HostDef {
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

const PROBE: &str = r#"
fn before()->u128 {event(10,true); 2}
fn after()->u64 {event(20,true); 1}
fn add(a:u128,b:u64,c:u64)->u128 {a+(b as u128)+(c as u128)}
fn operation()->Result<u128,Fault> {
    let mut result = 0u128;
    for i in 1usize..2usize {
        result = add(before(),checked(sample(9),i)?,after());
    }
    event(25,true);
    Ok(result)
}
fn caller()->u128 {
    let value = match operation() {
        Ok(v) => v,
        Err(Fault::ZeroAt(pos)) => 100 + pos as u128,
        Err(Fault::Missing) => 999,
    };
    event(30, true);
    value
}
fn bounds(i:usize)->Result<u64,Fault> {
    let a=[0u64,42];
    let x=checked(a[i],i)?;
    Ok(x)
}
"#;

fn probe() -> String {
    format!("{}\n{PROBE}", COMMON.split_once("fn main()").unwrap().0)
}

#[test]
fn suspend_once_then_return_from_inner_call_only() {
    let src = probe();
    let (m, c) = checked(&src, &IO);
    let entry = fn_find_name(&src, &m, &c, "caller");
    let mut ast = Box::new(INSTANCE_INIT);
    #[cfg(feature = "bytecode")]
    use bytecode::*;
    #[cfg(feature = "bytecode")]
    let mut code = vec![EMPTY; code_capacity(&m, &c)];
    #[cfg(feature = "bytecode")]
    let prog = compile(&m, &c, &IO, &mut code).unwrap();
    #[cfg(feature = "bytecode")]
    let mut stacks = Box::new(STACKS_INIT);
    #[cfg(feature = "bytecode")]
    let mut vm = Vm::new(&prog, &mut stacks);
    for (reply, expected, trace) in [
        (
            39,
            42,
            "event 10 1\nsample 9\nevent 20 1\nevent 25 1\nevent 30 1\n",
        ),
        (0, 101, "event 10 1\nsample 9\nevent 30 1\n"),
    ] {
        let mut actual = String::new();
        let reply = [reply];
        let mut status = machine::start(&m, &c, &mut ast, entry, &[], FUEL);
        #[cfg(feature = "bytecode")]
        let mut vstatus = vm.start(entry, &[], FUEL);
        while status == RAN_HOST {
            let args = ast.host_arg_slots();
            #[cfg(feature = "bytecode")]
            {
                assert_eq!(vstatus, RAN_HOST);
                assert_eq!(
                    vm.request(),
                    Some((ast.host_id, args, ast.host_ret as usize))
                );
            }
            let ret: &[u64] = match ast.host_id {
                0 => {
                    actual.push_str(&format!("sample {}\n", args[0]));
                    &reply
                }
                1 => {
                    actual.push_str(&format!("event {} {}\n", args[0], args[1]));
                    &[]
                }
                _ => panic!("unexpected host call"),
            };
            status = machine::resume(&m, &c, &mut ast, ret);
            #[cfg(feature = "bytecode")]
            {
                vstatus = vm.resume(ret);
            }
        }
        assert_eq!(status, RAN_DONE);
        assert_eq!(actual, trace);
        assert_eq!(ast.result(), [expected, 0]);
        #[cfg(feature = "bytecode")]
        {
            assert_eq!(vstatus, RAN_DONE);
            assert_eq!(vm.result(), ast.result());
            assert!(vm.request().is_none());
        }
        let native = format!(
            r#"{src}
fn sample(x:u64)->u64 {{ println!("sample {{x}}"); {} }}
fn event(x:u64,b:bool) {{ println!("event {{x}} {{}}",b as u64); }}
fn main() {{ assert_eq!(caller(),{expected}); }}
"#,
            reply[0]
        );
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"));
        let path = dir.join(format!("probe_{}.rs", reply[0]));
        let exe = path.with_extension("bin");
        std::fs::write(&path, native).unwrap();
        let out = rustc(&path, &exe, false);
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let out = Command::new(exe).output().unwrap();
        assert!(out.status.success());
        assert_eq!(out.stdout, trace.as_bytes());
    }
}

#[test]
fn traps_are_distinct_from_domain_errors() {
    let src = probe();
    let (m, c) = checked(&src, &IO);
    let entry = fn_find_name(&src, &m, &c, "bounds");
    let mut ast = Box::new(INSTANCE_INIT);
    #[cfg(feature = "bytecode")]
    use bytecode::*;
    #[cfg(feature = "bytecode")]
    let mut code = vec![EMPTY; code_capacity(&m, &c)];
    #[cfg(feature = "bytecode")]
    let prog = compile(&m, &c, &IO, &mut code).unwrap();
    #[cfg(feature = "bytecode")]
    let mut stacks = Box::new(STACKS_INIT);
    #[cfg(feature = "bytecode")]
    let mut vm = Vm::new(&prog, &mut stacks);
    for (index, fuel, err) in [
        (0, FUEL, 0),
        (2, FUEL, E_T_OOB),
        (0, 1, E_T_FUEL),
        (1, FUEL, 0),
    ] {
        let status = machine::start(&m, &c, &mut ast, entry, &[index], fuel);
        if err == 0 {
            assert_eq!(status, RAN_DONE);
            assert_eq!(
                ast.result(),
                if index == 0 { [1, 1, 0] } else { [0, 42, 0] }
            );
        } else {
            assert_eq!(status, RAN_TRAP);
            assert_eq!(ast.trap_code, err);
        }
        #[cfg(feature = "bytecode")]
        {
            assert_eq!(vm.start(entry, &[index], fuel), status);
            assert_eq!(vm.trap.code, err);
            if err == 0 {
                assert_eq!(vm.result(), ast.result());
            } else {
                assert!(vm.result().is_empty());
            }
            if err == E_T_OOB {
                assert_eq!(vm.trap.span.lo, ast.trap_lo);
            }
        }
    }
}

const LAYOUT: &str = r#"
#[derive(Copy,Clone)]
enum Payload { Many(u64,u128,[u64;2]), Flag(bool), Empty }
fn make(k:u64)->Payload {
    if k==0 {Payload::Many(5,u128::MAX,[7,9])}
    else if k==1 {Payload::Flag(false)}
    else {Payload::Empty}
}
fn relay(p:Payload)->Payload {p}
fn nested(x:Result<Option<u128>,Payload>, v:bool)->Result<Option<u128>,Payload>{
    if v { x } else { Err(Payload::Empty) }
}
"#;

#[test]
fn reused_buffers_zero_the_inactive_variant_and_check_nested_arguments() {
    let (m, c) = checked(LAYOUT, &EMPTY_API);
    let [make, relay, nested] =
        ["make", "relay", "nested"].map(|s| fn_find_name(LAYOUT, &m, &c, s));
    let full = [0, 5, u64::MAX, u64::MAX, 7, 9];
    let short = [1, 0, 0, 0, 0, 0];
    let empty = [2, 0, 0, 0, 0, 0];
    let mut cases = Vec::new();
    for _ in 0..16 {
        for (k, result) in [(0, full), (1, short), (0, full), (2, empty)] {
            cases.push((make, vec![k], Some(result.to_vec())));
            cases.push((relay, result.to_vec(), Some(result.to_vec())));
        }
    }
    for bad in [[3, 0, 0, 0, 0, 0], [1, 2, 0, 0, 0, 0], [2, 0, 0, 0, 0, 9]] {
        cases.push((relay, bad.to_vec(), None));
    }
    for arg in [
        [0, 1, 0, 1, 0, 0, 0, 1],
        [1, 0, 5, 0, 1, 7, 9, 1],
        [0, 0, 0, 0, 0, 0, 0, 1],
    ] {
        cases.push((nested, arg.to_vec(), Some(arg[..7].to_vec())));
    }
    for bad in [
        [0, 2, 0, 0, 0, 0, 0, 1],
        [1, 1, 2, 0, 0, 0, 0, 1],
        [0, 0, 0, 1, 0, 0, 0, 1],
        [0, 1, 0, 0, 0, 0, 0, 2],
    ] {
        cases.push((nested, bad.to_vec(), None));
    }
    let mut ast = Box::new(INSTANCE_INIT);
    for (entry, args, result) in &cases {
        let status = machine::start(&m, &c, &mut ast, *entry, args, FUEL);
        if let Some(expected) = result {
            assert_eq!(status, RAN_DONE);
            assert_eq!(ast.result(), expected);
        } else {
            assert_eq!(status, RAN_TRAP);
            assert_eq!(ast.trap_code, E_T_HOST);
        }
    }
    #[cfg(feature = "bytecode")]
    {
        use bytecode::*;
        let mut code = vec![EMPTY; code_capacity(&m, &c)];
        let prog = compile(&m, &c, &EMPTY_API, &mut code).unwrap();
        let used = prog.len()
            + (prog.storage().entry_bytes + prog.storage().descriptor_bytes)
                / std::mem::size_of::<Instruction>();
        assert!(prog.storage().descriptor_bytes > 0);
        let mut exact = vec![EMPTY; used];
        let err = compile(&m, &c, &EMPTY_API, &mut exact[..used - 1])
            .err()
            .unwrap();
        assert!(err.out_of_space());
        let prog = compile(&m, &c, &EMPTY_API, &mut exact).unwrap();
        drop((m, c, code));
        let mut stack = Box::new(STACKS_INIT);
        let mut vm = Vm::new(&prog, &mut stack);
        for (entry, args, result) in cases {
            let status = vm.start(entry, &args, FUEL);
            if let Some(expected) = result {
                assert_eq!(status, RAN_DONE);
                assert_eq!(vm.result(), expected);
            } else {
                assert_eq!(status, RAN_TRAP);
                assert_eq!(vm.trap.code, E_T_HOST);
                assert!(vm.result().is_empty());
            }
        }
    }
}
