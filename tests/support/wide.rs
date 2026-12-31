use super::*;
use std::fmt::Write;

#[test]
fn dynamic_operands_and_traps() {
    let mut source = String::new();
    let mut cases = Vec::new();
    const MAX: u128 = i128::MAX as u128;
    const MIN: u128 = i128::MIN as u128;
    for signed in [false, true] {
        let kind = if signed { "i128" } else { "u128" };
        let name = if signed { "signed" } else { "unsigned" };
        writeln!(
            source,
            "fn {name}(a:{kind},b:{kind},op:u64)->{kind} {{
              event(a as u64,true);
              let answer = match op {{
                0=>a+b, 1=>a-b, 2=>a*b, 3=>a/b, 4=>a%b,
                5=>a<<b, 6=>a>>b, 7=>a&b, 8=>a|b, 9=>a^b, 10=>!a,
                11=>(a<b) as {kind}, 12=>(a>=b) as {kind},
                13=>a.wrapping_mul(b), 14=>a.saturating_add(b),
                15=>{{ let mut x=a; x+=b; x }},
                16=>{{ let mut x=a; x<<=b; x }},
                17=>{{ let mut x=a as u32; x>>=b; x as {kind} }},
                18=>((a as u64)<<b) as {kind},
                _=>{}
              }};
              event((answer>>64) as u64,false); answer
        }}",
            if signed { "-a" } else { "a.wrapping_neg()" }
        )
        .unwrap();
        for op in 0..20 {
            let inputs: &[(u128, u128)] = match op {
                5 | 6 | 16..=18 => &[
                    (1, 0),
                    (3, 63),
                    (MIN, 64),
                    (1, 127),
                    (1, 128),
                    (1, 1 << 64),
                    (1, u128::MAX),
                ],
                _ => &[
                    (0, 0),
                    (u64::MAX as u128, 1),
                    (1 << 64, 7),
                    (MAX, 1),
                    (MIN, u128::MAX),
                    (u128::MAX, MIN),
                    (MIN, 2),
                    (u128::MAX, 1),
                    (u128::MAX, 0),
                ],
            };
            for &(a, b) in inputs {
                cases.push((name, kind, op, a, b));
            }
        }
    }
    assert_eq!(cases.len(), 340);
    let (m, c) = checked(&source, &API);
    let mut code = vec![EMPTY; code_capacity(&m, &c)];
    let program = compile(&m, &c, &API, &mut code).unwrap();
    let mut stacks = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&program, &mut stacks);
    let mut ast = Box::new(INSTANCE_INIT);
    let mut harness =
        format!("{source}\n{SHIMS}\nfn main(){{std::panic::set_hook(Box::new(|_|{{}}));\n");
    let mut expected = String::new();
    let mut traps = 0;
    for (name, kind, op, a, b) in cases {
        writeln!(
            harness,
            "match std::panic::catch_unwind(|| {name}({a}u128 as {kind},{b}u128 as {kind},{op})) {{
                 Ok(x)=>println!(\"ok {{}} {{}}\", x as u64,(x>>64) as u64),
                 Err(_)=>println!(\"trap\"),
            }}"
        )
        .unwrap();
        let args = [a as u64, (a >> 64) as u64, b as u64, (b >> 64) as u64, op];
        let fi = fn_find_name(&source, &m, &c, name);
        let mut left = Trace::default();
        let mut right = Trace::default();
        let status = call(&source, &m, &c, &mut ast, &mut left, name, &args, FUEL);
        assert_eq!(
            status,
            vm.call(fi, &args, FUEL, &mut right),
            "{kind} {op} {a} {b}"
        );
        assert_eq!(left, right);
        for (id, args) in right.0 {
            writeln!(expected, "{id} {} {}", args[0], args[1]).unwrap();
        }
        if status == SR_OK {
            assert_eq!(ast.result(), vm.result());
            let [lo, hi] = vm.result() else { panic!() };
            writeln!(expected, "ok {lo} {hi}").unwrap();
        } else {
            assert_eq!(status, SR_E_TRAP);
            assert_eq!(ast.trap_code, E_T_ARITH);
            assert_eq!(vm.trap.code, E_T_ARITH);
            assert_eq!(
                (ast.trap_lo, ast.trap_hi),
                (vm.trap.span.lo, vm.trap.span.hi)
            );
            assert!(vm.result().is_empty());
            expected.push_str("trap\n");
            traps += 1;
        }
    }
    assert!(traps > 30);
    harness.push('}');
    let (ok, log) = native("wide", &harness);
    assert!(ok);
    assert_eq!(log.lines().count(), expected.lines().count());
    for (i, (a, b)) in log.lines().zip(expected.lines()).enumerate() {
        assert_eq!(a, b, "native vs VM at event {i}");
    }
}

#[test]
fn wide_ranges_inference_and_composite_stores() {
    compare(
        "wide_range",
        r#"
        fn demo(x:u64)->u64 {
            let mut n=0;
            let guard=x;
            n += u64::MAX as u128;
            let mut a=[n,1u128];
            let mut total=0i128;
            for k in -2i128..2i128 { total+=k; }
            for i in u128::MAX-1..=u128::MAX { a[0]+=1u128; }
            let y=&mut a[0];
            *y <<= 1u32;
            event(guard,total == -2);
            (a[0]>>64) as u64 + a[0] as u64
        }
    "#,
        &[(8, 0), (0, 0)],
    );
}

#[test]
fn wide_host_suspend_resume_and_fuel() {
    const ECHO: HostDef = HostDef {
        structs: &[],
        fns: &[HostFnDef {
            name: "echo",
            params: &[ht(TY_U128)],
            ret: ht(TY_U128),
        }],
    };
    let src = "fn f(x:u128)->u128 { echo(x+1) + 1 }";
    let (m, c) = checked(src, &ECHO);
    let mut code = vec![EMPTY; code_capacity(&m, &c)];
    let p = compile(&m, &c, &ECHO, &mut code).unwrap();
    let mut stacks = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&p, &mut stacks);
    let args = [u64::MAX, 1];
    let mut ast = Box::new(INSTANCE_INIT);
    assert_eq!(machine::start(&m, &c, &mut ast, 0, &args, FUEL), RAN_HOST);
    assert_eq!(vm.start(0, &args, FUEL), RAN_HOST);
    assert_eq!(ast.host_arg_slots(), &[0, 2]);
    assert_eq!(vm.request(), Some((0, &[0, 2][..], 2)));
    assert_eq!(vm.resume(&[0]), RAN_TRAP);
    assert_eq!(vm.trap.code, E_T_HOST);
    assert_eq!(vm.start(0, &args, FUEL), RAN_HOST);
    assert_eq!(vm.resume(&[0, 2]), RAN_DONE);
    assert_eq!(machine::resume(&m, &c, &mut ast, &[0, 2]), RAN_DONE);
    assert_eq!(ast.result(), vm.result());
    assert_eq!(vm.result(), &[1, 2]);
    let cost = FUEL - vm.remaining();
    assert_eq!(vm.start(0, &args, cost - 1), RAN_HOST);
    assert_eq!(vm.resume(&[0, 2]), RAN_TRAP);
    assert_eq!(vm.trap.code, E_T_FUEL);
    assert_eq!(vm.start(0, &args, cost), RAN_HOST);
    assert_eq!(vm.resume(&[0, 2]), RAN_DONE);
    assert_eq!(vm.remaining(), 0);
}
