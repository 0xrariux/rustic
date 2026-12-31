use competitive::*;
macro_rules! script {
    ($module:ident,$file:literal,$body:expr) => {
        mod $module {
            #[allow(unused_imports)]
            use super::*;
            include!(concat!("../../scripts/rust/", $file, ".rs"));
            pub fn call(i: &Input) -> Out {
                ($body)(i)
            }
        }
    };
}
script!(pass, "pass", |i: &Input| one(run(i.i())));
script!(integer, "integer", |i: &Input| one(run(i.i())));
script!(physics, "physics", |i: &Input| real(run(i.x())));
script!(host1, "host1", |i: &Input| one(run(i.i())));
script!(host9, "host9", |i: &Input| one(run(i.i())));
macro_rules! decision {
    ($m:ident,$f:literal) => {
        script!($m, $f, |i: &Input| one(
            adjust(i.i() as i32, i.a[1] != 0) as i64
        ));
    };
}
decision!(decisions, "decisions");
decision!(branches, "decisions.trace");
macro_rules! report {
    ($m:ident,$f:literal) => {
        script!($m, $f, |i: &Input| {
            let (c, v) = run([i.a[0], i.a[1]], i.a[2] as usize);
            [c, v as u64, ((v as u128) >> 64) as u64]
        });
    };
}
report!(common, "report");
report!(common_trace, "report.trace");
report!(wide, "wide");
report!(wide_trace, "wide.trace");
macro_rules! telemetry {
    ($cache:ident,$c:literal,$copy:ident,$x:literal,$n:literal) => {
        script!($cache, $c, |i: &Input| {
            let (v, n) = run(i.i() as usize);
            [v, n as u64, 0]
        });
        script!($copy, $x, |i: &Input| {
            let (v, n) = run(i.a[..$n].try_into().unwrap(), i.a[$n] as usize);
            [v, n as u64, 0]
        });
    };
}
telemetry!(cache32, "cache32", copy32, "copy32", 32);
telemetry!(cache256, "cache256", copy256, "copy256", 256);
script!(batch_int, "batch_int", |i: &Input| one(batch(
    std::array::from_fn(|j| i.a[j] as i64)
)));
script!(batch_fp, "batch_fp", |i: &Input| real(batch(
    std::array::from_fn(|j| f64::from_bits(i.a[j]))
)));
script!(batch_dec, "batch_dec", |i: &Input| one(
    batch(std::array::from_fn(|j| i.a[j] as i32)) as i64
));
script!(batch_trace, "batch_dec.trace", |i: &Input| one(batch(
    std::array::from_fn(|j| i.a[j] as i32)
) as i64));
mod hvac {
    use super::{log, relay as relay_send, Input, Out, COMMANDS};
    #[derive(Clone, Copy)]
    struct Env {
        hour: i64,
    }
    struct Sensor {
        value: f64,
        age_s: i64,
        known: bool,
    }
    fn sensor(name: &str) -> Sensor {
        let (value, age_s, known) = competitive::sensor(name);
        Sensor {
            value,
            age_s,
            known,
        }
    }
    include!("../../scripts/rust/hvac.rs");
    pub fn call(i: &Input) -> Out {
        let prev = |a: &[u64]| State {
            mode: [Mode::Off, Mode::Heat, Mode::Cool, Mode::Auto][a[0] as usize],
            heating: a[1] != 0,
            cooling: a[2] != 0,
        };
        let s = match i.op {
            0 => tick(
                Env {
                    hour: i.a[5] as i64,
                },
                prev(&i.a[8..]),
            ),
            1 => init(),
            op => command(prev(&i.a), COMMANDS[op - 2]),
        };
        [s.mode as u64, s.heating as u64, s.cooling as u64]
    }
}
fn main() {
    let p = Plan::load("native", "");
    macro_rules! dispatch {
        ($($m:ident),*)=>{match (p.kind.as_str(),p.trace){
            ("decisions",true)=>p.start().ready(branches::call),
            ("batch_dec",true)=>p.start().ready(batch_trace::call),
            ("wide",true)=>p.start().ready(wide_trace::call),
            ("report",true)=>p.start().ready(common_trace::call),
            ("report",false)=>p.start().ready(common::call),
            $((stringify!($m),_)=>p.start().ready($m::call),)*
            _=>panic!()
        }}
    }
    dispatch!(
        pass, integer, physics, decisions, host1, host9, batch_int, batch_fp, batch_dec, cache32,
        cache256, copy32, copy256, hvac, wide
    );
}
