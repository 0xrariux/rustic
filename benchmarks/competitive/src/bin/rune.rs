use competitive::*;
use rune::{Context, Diagnostics, Module, Source, Sources, Vm};
use std::sync::Arc;
fn main() {
    let p = Plan::load("rune", "rn");
    let mut time = p.start();
    let mut context = Context::with_default_modules().unwrap();
    let mut m = Module::new();
    if p.kind.starts_with("host") {
        m.function("h", h).build().unwrap();
    }
    if p.trace {
        m.function("mark", mark).build().unwrap();
    }
    if p.kind == "hvac" {
        m.function("sensor", sensor).build().unwrap();
        m.function("relay_send", relay).build().unwrap();
        m.function("log", log).build().unwrap();
    }
    context.install(m).unwrap();
    let runtime = Arc::new(context.runtime().unwrap());
    time.initialized();
    let mut sources = Sources::new();
    sources
        .insert(Source::new("bench", &p.source).unwrap())
        .unwrap();
    let mut diag = Diagnostics::new();
    let unit = Arc::new(
        rune::prepare(&mut sources)
            .with_context(&context)
            .with_diagnostics(&mut diag)
            .build()
            .unwrap_or_else(|e| {
                diag.emit(
                    &mut rune::termcolor::StandardStream::stderr(
                        rune::termcolor::ColorChoice::Never,
                    ),
                    &sources,
                )
                .unwrap();
                panic!("{e}");
            }),
    );
    let n = p.instances();
    let states: Vec<_> = (0..n)
        .map(|_| {
            let vm = Vm::new(runtime.clone(), unit.clone());
            let fs: Vec<_> = p
                .names()
                .into_iter()
                .map(|name| vm.lookup_function([name]).unwrap())
                .collect();
            (vm, fs)
        })
        .collect();
    let k = p.kind.as_str();
    let mut j = 0;
    time.ready(|i| {
        let (_, f) = &states[j];
        if n > 1 {
            j = (j + 1) % n;
        }
        match k {
            "physics" => real(f[0].call((i.x(),)).into_result().unwrap()),
            "decisions" => one(f[0].call((i.i(), i.a[1] != 0)).into_result().unwrap()),
            "hvac" => state(
                match i.op {
                    0 => f[0].call(i.tick()),
                    1 => f[1].call(()),
                    _ => f[2].call(i.command()),
                }
                .into_result()
                .unwrap(),
            ),
            "cache32" | "cache256" => two(f[0].call((i.i(),)).into_result().unwrap()),
            "report" | "copy32" | "copy256" => two(f[0].call(i.window()).into_result().unwrap()),
            "batch_fp" => real(f[0].call((i.floats(),)).into_result().unwrap()),
            "batch_int" | "batch_dec" => one(f[0].call((i.nums(),)).into_result().unwrap()),
            _ => one(f[0].call((i.i(),)).into_result().unwrap()),
        }
    })
}
