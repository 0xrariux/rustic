use competitive::*;
use mimas::{
    vm::{conversion::MimasType, Args},
    Vm,
};
fn main() {
    let p = Plan::load("mimas", "mim");
    let time = p.start();
    let mut vm = Vm::compile(&p.source, |api| {
        mimas::library::std(api);
        if p.trace {
            api.add_named("mark", |_: mimas::Ctx, x: i64| mark(x));
        }
        if p.kind.starts_with("host") {
            api.add_named("h", |_: mimas::Ctx, x: i64| h(x));
        }
        if p.kind == "hvac" {
            api.add_named("sensor", |_: mimas::Ctx, s: String| sensor(&s));
            api.add_named("relay_send", |_: mimas::Ctx, s: String, c: i64, b: bool| {
                relay(&s, c, b)
            });
            api.add_named("log", |_: mimas::Ctx, s: String| log(&s));
        }
    })
    .unwrap_or_else(|e| panic!("{e:?}"));
    vm.run().unwrap();
    macro_rules! find {
        ($id:expr,$sample:expr,$ty:ty) => {{
            let f = vm.root().function($id).unwrap().clone();
            f.check(
                $id,
                &$sample.tys(vm.registry()),
                <$ty>::mimas_ty(vm.registry()).as_ref(),
            )
            .unwrap();
            f
        }};
    }
    macro_rules! run {
        ($ret:ty,$to:ident,$arg:expr) => {{
            let f = find!(p.name(), ($arg)(&p.inputs[0]), $ret);
            time.ready(|i| {
                $to(vm
                    .call_function::<$ret, _>(&f, ($arg)(i), |_| ())
                    .unwrap()
                    .0)
            });
        }};
    }
    match p.kind.as_str() {
        "hvac" => {
            type State = (i64, bool, bool);
            let tick = find!("tick", (0i64, 0i64, false, false), State);
            let init = find!("init", (), State);
            let cmd = find!("command", (0i64, false, false, ""), State);
            time.ready(|i| {
                state(
                    match i.op {
                        0 => vm.call_function::<State, _>(&tick, i.tick(), |_| ()),
                        1 => vm.call_function::<State, _>(&init, (), |_| ()),
                        _ => vm.call_function::<State, _>(&cmd, i.command(), |_| ()),
                    }
                    .unwrap()
                    .0,
                )
            })
        }
        "physics" => run!(f64, real, |i: &Input| (i.x(),)),
        "decisions" => run!(i64, one, |i: &Input| (i.i(), i.a[1] != 0)),
        "report" | "copy32" | "copy256" => run!((i64, i64), two, Input::window),
        "cache32" | "cache256" => run!((i64, i64), two, |i: &Input| (i.i(),)),
        "batch_fp" => run!(f64, real, |i: &Input| (i.floats(),)),
        "batch_int" | "batch_dec" => run!(i64, one, |i: &Input| (i.nums(),)),
        _ => run!(i64, one, |i: &Input| (i.i(),)),
    }
}
