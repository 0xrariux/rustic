//! Pilote commun. Les fichiers, les arguments du processus et les sorties
//! texte restent en dehors des intervalles mesurés.
use std::{
    cell::{Cell, RefCell},
    fmt::Write,
    hint::black_box,
    time::Instant,
};
pub type Out = [u64; 3];
pub const COMMANDS: [&str; 5] = [
    "mode off",
    "mode heat",
    "mode cool",
    "mode auto",
    "room_temp",
];
pub struct Input {
    pub op: usize,
    pub reading: Out,
    pub a: Box<[u64]>,
}
impl Input {
    pub fn i(&self) -> i64 {
        self.a[0] as i64
    }
    pub fn x(&self) -> f64 {
        f64::from_bits(self.a[0])
    }
    pub fn nums(&self) -> Vec<i64> {
        self.a.iter().map(|&x| x as i64).collect()
    }
    pub fn floats(&self) -> Vec<f64> {
        self.a.iter().map(|&x| f64::from_bits(x)).collect()
    }
    pub fn window(&self) -> (Vec<i64>, i64) {
        let mut v = self.nums();
        let n = v.pop().unwrap();
        (v, n)
    }
    pub fn tick(&self) -> (i64, i64, bool, bool) {
        (
            self.a[5] as i64,
            self.a[8] as i64,
            self.a[9] != 0,
            self.a[10] != 0,
        )
    }
    pub fn command(&self) -> (i64, bool, bool, &'static str) {
        (
            self.i(),
            self.a[1] != 0,
            self.a[2] != 0,
            COMMANDS[self.op - 2],
        )
    }
}
pub fn one(x: i64) -> Out {
    [x as u64, 0, 0]
}
pub fn real(x: f64) -> Out {
    [x.to_bits(), 0, 0]
}
pub fn two((a, b): (i64, i64)) -> Out {
    [a as u64, b as u64, 0]
}
pub fn state((m, h, c): (i64, bool, bool)) -> Out {
    [m as u64, h as u64, c as u64]
}
thread_local! {
    static READING:Cell<Out>=const {Cell::new([0;3])};
    static CALLS:Cell<u64>=const {Cell::new(0)};
    static TRACE:RefCell<Option<String>>=const {RefCell::new(None)};
}
fn event(f: impl FnOnce(&mut String)) {
    CALLS.set(CALLS.get() + 1);
    TRACE.with_borrow_mut(|s| {
        if let Some(s) = s {
            f(s)
        }
    });
}
#[inline(never)]
pub fn h(x: i64) -> i64 {
    let y = (17 * x + 23) % 65521;
    event(|s| write!(s, "h{x}={y};").unwrap());
    y
}
pub fn mark(i: i64) {
    TRACE.with_borrow_mut(|s| write!(s.as_mut().unwrap(), "m{i};").unwrap());
}
pub fn sensor(name: &str) -> (f64, i64, bool) {
    let [x, a, k] = READING.get();
    event(|s| write!(s, "s{name}={x},{a},{k};").unwrap());
    (f64::from_bits(x), a as i64, k != 0)
}
pub fn relay(name: &str, c: i64, on: bool) {
    event(|s| write!(s, "r{name},{c},{on};").unwrap());
}
pub fn log(msg: &str) {
    event(|s| write!(s, "l{msg};").unwrap());
}
fn checkpoint(label: &str) {
    println!("rss {label}");
    std::io::stdin().read_line(&mut String::new()).unwrap();
}
pub struct Plan {
    pub engine: String,
    pub kind: String,
    pub source: String,
    pub mode: String,
    pub count: usize,
    pub trace: bool,
    pub inputs: Vec<Input>,
    pub extra: Vec<Input>,
}
fn read(path: &str) -> Vec<Input> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|l| {
            let v: Vec<u64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            Input {
                op: v[0] as usize,
                reading: v[1..4].try_into().unwrap(),
                a: v[4..].into(),
            }
        })
        .collect()
}
impl Plan {
    pub fn load(engine: &str, ext: &str) -> Self {
        let v: Vec<String> = std::env::args().collect();
        let [_, e, case, k, mode, n] = v.as_slice() else {
            panic!("engine case kind mode count")
        };
        assert_eq!(e, engine);
        let trace = mode == "trace";
        let suffix = if trace && matches!(k.as_str(), "decisions" | "batch_dec" | "wide" | "report")
        {
            ".trace"
        } else {
            ""
        };
        let source = if ext.is_empty() {
            String::new()
        } else {
            std::fs::read_to_string(format!(
                "scripts/{ext}/{k}{suffix}.{}",
                if ext == "rust" { "rs" } else { ext }
            ))
            .unwrap()
        };
        let inputs = read(&format!("inputs/{case}"));
        let extra = if mode == "trace" || mode == "check" {
            read(&format!("inputs/{case}.test"))
        } else {
            vec![]
        };
        Self {
            engine: e.clone(),
            kind: k.clone(),
            mode: mode.clone(),
            count: n.parse().unwrap(),
            trace,
            source,
            inputs,
            extra,
        }
    }
    pub fn name(&self) -> &'static str {
        match self.kind.as_str() {
            "hvac" => "tick",
            "decisions" => "adjust",
            "batch_int" | "batch_fp" | "batch_dec" => "batch",
            _ => "run",
        }
    }
    pub fn names(&self) -> Vec<&'static str> {
        if self.kind == "hvac" {
            vec!["tick", "init", "command"]
        } else {
            vec![self.name()]
        }
    }
    pub fn memory(&self) -> bool {
        self.mode.starts_with("mem")
    }
    pub fn instances(&self) -> usize {
        if self.mode.ends_with('4') {
            4
        } else {
            1
        }
    }
    pub fn start(&self) -> Watch<'_> {
        // Initialise les compteurs du pilote avant toute phase mesurée.
        CALLS.set(0);
        TRACE.set(None);
        READING.set([0; 3]);
        Watch {
            plan: self,
            init: None,
            start: Instant::now(),
        }
    }
}
pub struct Watch<'a> {
    plan: &'a Plan,
    start: Instant,
    init: Option<Instant>,
}
fn add(sum: &mut Out, y: Out) {
    for j in 0..3 {
        sum[j] = sum[j].wrapping_add(y[j]);
    }
}
impl Watch<'_> {
    pub fn initialized(&mut self) {
        self.init = Some(Instant::now());
        if self.plan.memory() {
            checkpoint("init");
        }
    }
    pub fn ready(self, mut call: impl FnMut(&Input) -> Out) {
        let plan = self.plan;
        let hvac = plan.kind == "hvac";
        let mut invoke = |i: &Input| {
            let i = black_box(i);
            if hvac {
                READING.set(i.reading);
            }
            black_box(call(i))
        };
        let n = plan.inputs.len();
        if plan.trace || plan.mode == "check" {
            for i in plan.inputs.iter().chain(&plan.extra) {
                CALLS.set(0);
                if plan.trace {
                    TRACE.set(Some(String::new()))
                }
                let [a, b, c] = invoke(i);
                println!(
                    "{a} {b} {c} {} {}",
                    CALLS.get(),
                    TRACE.take().unwrap_or_default()
                );
            }
            return;
        }
        if plan.memory() {
            checkpoint("ready");
        }
        let usage = plan.mode == "usage";
        let ready = Instant::now();
        let mut first = invoke(&plan.inputs[0]);
        if usage {
            for i in 1..plan.count {
                add(&mut first, invoke(&plan.inputs[i % n]));
            }
        }
        let end = Instant::now();
        let direct = end.duration_since(self.start).as_nanos();
        let first_ns = end.duration_since(ready).as_nanos();
        let init = self
            .init
            .map_or(0, |t| t.duration_since(self.start).as_nanos());
        let prep = ready
            .duration_since(self.init.unwrap_or(self.start))
            .as_nanos();
        let first_calls = CALLS.get();
        let mut cycles = 0;
        let mut dt = 0;
        let mut sum = [0; 3];
        if !usage {
            let mut lap = |times: usize| {
                let mut out = [0; 3];
                for _ in 0..times {
                    for i in &plan.inputs {
                        add(&mut out, invoke(i));
                    }
                }
                black_box(out)
            };
            black_box(lap(3));
            if plan.memory() {
                checkpoint("warm");
            }
            cycles = plan.count;
            loop {
                CALLS.set(0);
                let before = Instant::now();
                sum = lap(cycles);
                dt = before.elapsed().as_nanos();
                if plan.mode != "cal" || dt >= 16_000_000 {
                    break;
                }
                cycles *= 2;
            }
        }
        println!("{} {init} {prep} {first_ns} {direct} {first_calls} {} {} {} {cycles} {n} {dt} {} {} {} {}",plan.engine,first[0],first[1],first[2],sum[0],sum[1],sum[2],if usage{0}else{CALLS.get()});
    }
}
