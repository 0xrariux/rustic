// Built against two private copies of the library by profile-prep.py.
#[cfg(not(growable))]
use rustic_script::bytecode::code_capacity as reservation;
#[cfg(growable)]
use rustic_script::bytecode::initial_capacity as reservation;
use rustic_script::{apis::*, bytecode::*, *};
use std::hint::black_box;
use std::time::Instant;

fn batch(n: usize, mut f: impl FnMut()) -> f64 {
    for _ in 0..10 {
        f();
    }
    let start = Instant::now();
    for _ in 0..n {
        f();
    }
    start.elapsed().as_nanos() as f64 / n as f64
}

struct Host;
impl Platform for Host {
    fn host_call(&mut self, id: u16, args: &[u64], ret: &mut [u64]) -> SrErr {
        black_box((id, args));
        if ret.len() == 3 {
            ret.copy_from_slice(&[30.5f64.to_bits(), 5, 1]);
        }
        SR_OK
    }
}

fn main() {
    let name = std::env::args().nth(1).unwrap();
    let path = format!("tests/data/{name}.rs");
    let src = std::fs::read_to_string(&path).unwrap();
    let (api, entry, args): (&HostDef, _, &[u64]) = match name.as_str() {
        "hvac" => (
            &HVAC_API,
            "tick",
            &[1_000_000, 1, 2026, 7, 16, 14, 0, 0, 3, 0, 0],
        ),
        "host" => (&TEST_API, "main", &[]),
        _ => (&EMPTY_API, "main", &[]),
    };
    let mut m = Box::new(MEM_INIT);
    let mut c = Box::new(CHK_INIT);
    assert!(check_source(&src, &mut m, &mut c, api));
    let capacity = reservation(&m, &c);
    let mut code = vec![EMPTY; capacity];
    let compile_ns = batch(1000, || {
        black_box(compile(&m, &c, api, black_box(&mut code)).unwrap());
    });
    print!("compile_ns={compile_ns:.2} ");
    if cfg!(repeat_validation) {
        return;
    }
    let read = batch(100, || {
        black_box(std::fs::read_to_string(&path).unwrap());
    });
    let pools = batch(100, || {
        black_box((Box::new(MEM_INIT), Box::new(CHK_INIT)));
    });
    let lex = batch(500, || {
        assert!(lex_source(&src, &mut m));
    });
    let parse = batch(500, || {
        m.node_n = 0;
        assert!(parse::parse(&src, &mut m));
    });
    // These four sources need no checker rewrites. Guard against future changes.
    let nodes = m.node_n;
    let check = batch(500, || {
        assert!(check::check(&src, &mut m, &mut c, api));
        assert_eq!(nodes, m.node_n);
    });
    let sizing = batch(5000, || {
        black_box(reservation(black_box(&m), &c));
    });
    let init = batch(2000, || {
        black_box(vec![EMPTY; black_box(capacity)]);
    });
    let ast = batch(500, || {
        black_box(Box::new(INSTANCE_INIT));
    });
    let vm = batch(500, || {
        black_box(Box::new(STACKS_INIT));
    });
    let strings = c.pool_n + c.str_n * std::mem::size_of::<check::StrEntry>();
    print!("read_ns={read:.2} pools_ns={pools:.2} lex_ns={lex:.2} parse_ns={parse:.2} check_ns={check:.2} sizing_ns={sizing:.2} init_ns={init:.2} ast_ns={ast:.2} vm_ns={vm:.2} strings_bytes={strings} ");
    // Independent end-to-end control, no inner timers. Reuse only source and checker pools.
    let fuel = 100_000_000;
    for count in [1, 10, 30, 100, 1000] {
        for bytecode in [false, true] {
            let total = batch((100 / count).max(3), || {
                assert!(check_source(&src, &mut m, &mut c, api));
                if bytecode {
                    let mut code = vec![EMPTY; reservation(&m, &c)];
                    let p = compile(&m, &c, api, &mut code).unwrap();
                    let mut stacks = Box::new(STACKS_INIT);
                    let mut vm = Vm::new(&p, &mut stacks);
                    for _ in 0..count {
                        let fi = check::fn_find_name(&src, &m, &c, entry);
                        assert_eq!(vm.call(fi, args, fuel, &mut Host), SR_OK);
                        black_box(vm.result());
                    }
                } else {
                    let mut ast = Box::new(INSTANCE_INIT);
                    for _ in 0..count {
                        assert_eq!(
                            call(&src, &m, &c, &mut ast, &mut Host, entry, args, fuel),
                            SR_OK
                        );
                        black_box(ast.result());
                    }
                }
            });
            print!(
                "full_{}_{count}_ns={total:.2} ",
                if bytecode { "vm" } else { "ast" }
            );
        }
    }
}
