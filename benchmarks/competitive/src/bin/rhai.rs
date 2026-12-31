use competitive::*;
use rhai::{Array, CallFnOptions, Dynamic, Engine, Scope};
fn nums(a: &[u64]) -> Array {
    a.iter().map(|&x| Dynamic::from_int(x as i64)).collect()
}
fn main() {
    let p = Plan::load(
        if cfg!(feature = "grain") {
            "grain"
        } else {
            "rhai"
        },
        "rhai",
    );
    let mut time = p.start();
    let mut engine = Engine::new();
    if p.kind.starts_with("host") {
        engine.register_fn("h", h);
    }
    if p.trace {
        engine.register_fn("mark", mark);
    }
    if p.kind == "hvac" {
        engine.register_fn("sensor", |name: &str| -> Array {
            let (x, a, k) = sensor(name);
            vec![x.into(), a.into(), k.into()]
        });
        engine.register_fn("relay_send", relay);
        engine.register_fn("log", log);
    }
    time.initialized();
    let ast = engine.compile(&p.source).unwrap();
    #[cfg(feature = "grain")]
    let code = rhai::grain::Compiler::new().compile(&ast);
    #[cfg(not(feature = "grain"))]
    let code = ast;
    #[cfg(feature = "grain")]
    if p.trace {
        eprintln!("residual={}", code.residual_count());
    }
    let n = p.instances();
    let mut states: Vec<_> = (0..n)
        .map(|_| {
            let mut scope = Scope::new();
            #[cfg(not(feature = "grain"))]
            let runtime = {
                engine.run_ast_with_scope(&mut scope, &code).unwrap();
                &engine
            };
            #[cfg(feature = "grain")]
            let runtime = {
                let mut vm = rhai::grain::Vm::new(&engine);
                let _ = vm.eval_with_scope(&mut scope, &code).unwrap();
                vm
            };
            (runtime, scope)
        })
        .collect();
    let name = p.name();
    let k = p.kind.as_str();
    let mut j = 0;
    time.ready(|i| {
        let (runtime, scope) = &mut states[j];
        if n > 1 {
            j = (j + 1) % n;
        }
        macro_rules! invoke {
            ($name:expr,$args:expr,$ret:ty) => {
                runtime
                    .call_fn_with_options::<$ret>(
                        CallFnOptions::new().eval_ast(false),
                        scope,
                        &code,
                        $name,
                        $args,
                    )
                    .unwrap()
            };
        }
        match k {
            "physics" => real(invoke!(name, (i.x(),), f64)),
            "decisions" => one(invoke!(name, (i.i(), i.a[1] != 0), i64)),
            "hvac" => {
                let v = match i.op {
                    0 => invoke!("tick", i.tick(), Array),
                    1 => invoke!("init", (), Array),
                    _ => invoke!("command", i.command(), Array),
                };
                state((
                    v[0].as_int().unwrap(),
                    v[1].as_bool().unwrap(),
                    v[2].as_bool().unwrap(),
                ))
            }
            "cache32" | "cache256" | "copy32" | "copy256" | "report" => {
                let (n, w) = i.a.split_last().unwrap();
                let v = if w.is_empty() {
                    invoke!(name, (*n as i64,), Array)
                } else {
                    invoke!(name, (nums(w), *n as i64), Array)
                };
                two((v[0].as_int().unwrap(), v[1].as_int().unwrap()))
            }
            "batch_fp" => real(invoke!(
                name,
                (i.a.iter()
                    .map(|&x| Dynamic::from_float(f64::from_bits(x)))
                    .collect::<Array>(),),
                f64
            )),
            "batch_int" | "batch_dec" => one(invoke!(name, (nums(&i.a),), i64)),
            _ => one(invoke!(name, (i.i(),), i64)),
        }
    })
}
