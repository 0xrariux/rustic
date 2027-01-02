#![cfg(feature = "inspection")]
#![forbid(unsafe_code)]
use std::{
    fs,
    process::{Command, Output},
};
fn run(file: &str, engine: &str, opts: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_rustic-auto"));
    c.args(["inspect", file]);
    if engine != "ast" {
        c.args(["--engine", engine]);
    }
    c.args(opts).output().unwrap()
}
fn engines() -> impl Iterator<Item = &'static str> {
    ["ast", "bytecode"]
        .into_iter()
        .filter(|s| *s == "ast" || cfg!(feature = "bytecode"))
}
const ENABLE: &[&str] = &["--bounded-output", "--collections"];
#[test]
fn explicit_and_stable_order() {
    let file = "../examples/automation/cells/main.rs";
    for m in engines() {
        for grants in [
            &["--bounded-output"][..],
            &["--collections"],
            &["--collections", "--collections", "--bounded-output"],
        ] {
            let r = run(file, m, grants);
            assert!(!r.status.success() && r.stdout.is_empty());
        }
        let r = run(file, m, ENABLE);
        assert!(r.status.success(), "{r:?}");
        assert_eq!(r.stdout, b"1 draft\n1 addendum\n2 notes\n");
    }
}
#[test]
fn replay_option_model_and_refusals() {
    let dir = std::env::temp_dir().join(format!("cells-model-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let p = dir.join("main.rs");
    let file = p.to_str().unwrap();
    let mut state = 73u64;
    for _ in 0..8 {
        let mut model: [Option<String>; 8] = Default::default();
        let mut s = String::from("fn main(){let t=cells_new();");
        let mut expected = String::new();
        for step in 0..48 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1);
            let i = ((state >> 32) % 8) as usize;
            let j = ((state >> 48) % 8) as usize;
            if step % 3 == 0 {
                model.swap(i, j);
                s += &format!("cells_swap(t,{i},{j});");
            } else if let Some(value) = model[i].take() {
                s += &format!("stdout(cells_take(t,{i}));");
                expected += &value;
            } else {
                let value = if step % 5 == 1 {
                    String::new()
                } else {
                    format!("x{step}|")
                };
                s += &format!("cells_put(t,{i},text(\"{value}\"));");
                model[i] = Some(value);
            }
            s += &format!(
                "if cells_has(t,{i})!={} {{ status(7); }}stdout(cells_view(t,{i}));",
                model[i].is_some()
            );
            expected += model[i].as_deref().unwrap_or("");
        }
        s.push('}');
        fs::write(&p, s).unwrap();
        for m in engines() {
            let r = run(file, m, ENABLE);
            assert!(r.status.success(), "{r:?}");
            assert_eq!(r.stdout, expected.as_bytes());
        }
    }
    for (code,error) in [
  ("stdout(cells_take(t,0));","empty cell"),
  ("cells_put(t,262144,x);","cell index"),
  ("cells_put(t,0,x);cells_put(t,0,text(\"y\"));","occupied cell"),
  ("cells_put(t,0,x);stdout(x);","expired Text"),
  ("cells_put(t,0,x);let y=cells_view(t,0);let z=cells_take(t,0);cells_put(t,0,z);stdout(y);","expired Text"),
  ("push(cells_view(t,0),\"a\");","read-only"),
  ("cells_put(t,0,cells_view(t,1));","owned Text"),
  ("cells_put(t,0,x);stdout(cells_take(t,0));stdout(cells_take(t,0));","empty cell"),
 ]{
  fs::write(&p,format!("fn main(){{let t=cells_new();let x=text(\"x\");stdout(text(\"partial\"));{code}}}")).unwrap();
  for m in engines(){let r=run(file,m,ENABLE);
   assert!(!r.status.success()&&r.stdout.is_empty()&&String::from_utf8_lossy(&r.stderr).contains(error),"{r:?}");}
 }
    fs::remove_dir_all(dir).unwrap();
}
