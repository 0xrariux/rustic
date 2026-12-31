//! Exercise the real HVAC source. Only environment types, inputs and host I/O
//! are provided by the harness. All decisions come from tests/data/hvac.rs.
use super::*;
use rustic_script::apis::HVAC_API;
use std::fmt::Write;

const SOURCE: &str = include_str!("../data/hvac.rs");
const NATIVE: &str = r#"
#[derive(Clone, Copy)]
struct Env { now_s:i64,dow:i64,year:i64,month:i64,day:i64,hour:i64,minute:i64,second:i64 }
#[derive(Clone, Copy)]
struct Sensor { value:f64, age_s:i64, known:bool }
thread_local! {
    static READING:std::cell::Cell<Sensor> = std::cell::Cell::new(Sensor {value:0.0, age_s:0, known:false});
}
fn sensor(name:&str) -> Sensor {
    println!("sensor {name}");
    READING.with(|r| r.get())
}
fn relay_send(name:&str, channel:i64, enabled:bool) {
    println!("relay {name} {channel} {enabled}");
}
fn log(msg:&str) { println!("log {msg}"); }
fn show(s:State) {println!("state {} {} {}", s.mode as u64, s.heating as u64, s.cooling as u64);}
fn main() {
    show(init());
    for name in COMMANDS {
        show(command(State{mode:Mode::Cool,heating:false,cooling:true}, name));
    }
    for mode in [Mode::Off, Mode::Heat, Mode::Cool, Mode::Auto] {
        for old in 0..3 {
            for hour in HOURS {
                for t in TEMPS {
                    for (age,known) in QUALITY {
                        let env=Env {now_s:1000000,dow:1,year:2026,month:7,day:16,hour,minute:0,second:0};
                        let state=State {mode, heating:old==1, cooling:old==2};
                        READING.with(|r|r.set(Sensor {value:t as f64/100.0,age_s:age,known}));
                        show(tick(env,state));
                    }
                }
            }
        }
    }
}
"#;

// Compiled into both runners so that a new input cannot silently miss one path.
macro_rules! inputs {
    ($($item:item)*) => { $($item)* const INPUTS:&str = stringify!($($item)*); };
}
inputs! {
    const COMMANDS:[&str;5] = ["mode off","mode heat","mode cool","mode auto","room_temp"];
    const HOURS:[i64;4] = [5,6,21,22];
    const TEMPS:[i64;11] = [1849,1850,1899,1900,2049,2050,2099,2100,2101,2150,2151];
    const QUALITY:[(i64,bool);3] = [(120,true),(121,true),(0,false)];
}

#[derive(Default)]
struct Host {
    reading: [u64; 3],
    events: Vec<(u16, Vec<u64>)>,
}
impl Platform for Host {
    fn host_call(&mut self, id: u16, args: &[u64], ret: &mut [u64]) -> SrErr {
        assert!(matches!(id, 0 | 4 | 6));
        self.events.push((id, args.to_vec()));
        if id == 0 {
            ret.copy_from_slice(&self.reading);
        } else {
            assert!(ret.is_empty());
        }
        SR_OK
    }
}

#[test]
fn same_states_and_host_events_as_native() {
    let (mem, chk) = checked(SOURCE, &HVAC_API);
    let mut code = vec![EMPTY; 1024];
    let program = compile(&mem, &chk, &HVAC_API, &mut code).unwrap();
    let mut stacks = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&program, &mut stacks);
    let mut ast = Box::new(INSTANCE_INIT);
    let mut transcript = String::new();
    let mut count = 0;
    let mut run = |entry: &str, args: &[u64], reading: [u64; 3]| {
        let fi = fn_find_name(SOURCE, &mem, &chk, entry);
        let mut a = Host {
            reading,
            ..Host::default()
        };
        let mut b = Host {
            reading,
            ..Host::default()
        };
        assert_eq!(
            call(SOURCE, &mem, &chk, &mut ast, &mut a, entry, args, FUEL),
            SR_OK
        );
        assert_eq!(
            vm.call(fi, args, FUEL, &mut b),
            SR_OK,
            "{entry} args={args:?}, reading={reading:?}"
        );
        assert_eq!(
            vm.result(),
            ast.result(),
            "{entry} args={args:?}, reading={reading:?}"
        );
        assert_eq!(
            a.events, b.events,
            "{entry} args={args:?}, reading={reading:?}"
        );
        for (id, values) in b.events {
            let text = std::str::from_utf8(chk.str_bytes(values[0] as u32)).unwrap();
            match id {
                0 => writeln!(transcript, "sensor {text}"),
                4 => writeln!(
                    transcript,
                    "relay {text} {} {}",
                    values[1] as i64,
                    values[2] != 0
                ),
                6 => writeln!(transcript, "log {text}"),
                _ => unreachable!(),
            }
            .unwrap();
        }
        let [mode, heat, cool] = vm.result() else {
            panic!("wrong State width")
        };
        writeln!(transcript, "state {mode} {heat} {cool}").unwrap();
        count += 1;
    };
    run("init", &[], [0; 3]);
    for cmd in COMMANDS {
        let id = (0..chk.str_n)
            .find(|&i| chk.str_bytes(i as u32) == cmd.as_bytes())
            .unwrap();
        run("command", &[2, 0, 1, id as u64], [0; 3]);
    }
    for mode in 0..4 {
        for old in 0..3 {
            for hour in HOURS {
                for t in TEMPS {
                    for (age, known) in QUALITY {
                        let args = [
                            1_000_000,
                            1,
                            2026,
                            7,
                            16,
                            hour as u64,
                            0,
                            0,
                            mode,
                            (old == 1) as u64,
                            (old == 2) as u64,
                        ];
                        run(
                            "tick",
                            &args,
                            [(t as f64 / 100.0).to_bits(), age as u64, known as u64],
                        );
                    }
                }
            }
        }
    }
    assert_eq!(count, 1590);
    let (ok, native_log) = native("hvac", &format!("{SOURCE}\n{INPUTS}\n{NATIVE}"));
    assert!(ok);
    assert_eq!(native_log.lines().count(), transcript.lines().count());
    for (i, (a, b)) in native_log.lines().zip(transcript.lines()).enumerate() {
        assert_eq!(a, b, "native vs VM at event {i}");
    }
}

#[test]
fn invalid_state_is_rejected_before_sensor_io() {
    let (m, c) = checked(SOURCE, &HVAC_API);
    let fi = fn_find_name(SOURCE, &m, &c, "tick");
    let mut code = [EMPTY; 512];
    let program = compile(&m, &c, &HVAC_API, &mut code).unwrap();
    let mut stacks = Box::new(STACKS_INIT);
    let mut vm = Vm::new(&program, &mut stacks);
    let mut host = Host::default();
    for state in [[4, 0, 0], [3, 2, 0], [0, 0, u64::MAX]] {
        let mut args = [0; 11];
        args[8..].copy_from_slice(&state);
        assert_eq!(vm.call(fi, &args, FUEL, &mut host), SR_E_TRAP);
        assert_eq!(vm.trap.code, E_T_HOST);
        assert!(host.events.is_empty());
    }
}
