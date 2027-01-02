#![forbid(unsafe_code)]
mod analyze;
mod catalog;
mod tools;
use rustic_auto::tooling;
use serde_json::json;
use std::{env, io, process::ExitCode};

const USAGE:&str="rustic-dev check|preview|fmt FILE [--stdin] [--engine ast|bytecode] [--profile minimal|bytecode|bigint|full|macos-build|inspection] [--json] [--check (fmt only)]\nrustic-dev api|doctor [--profile PROFILE] [--json]\nFor reader_open, grant --stream NAME to rustic-auto run or inspect. Check --reader-profile for stream-reader-v1.\nUse inspect --bounded-output for Table and Spool (--output-profile). Cells requires --collections and a positive --collections-profile probe. A macOS Writer also requires --replace NAME or --create NAME.";
#[derive(Default)]
struct Options {
    cmd: String,
    path: String,
    profile: String,
    vm: bool,
    stdin: bool,
    json: bool,
    dry: bool,
}
impl Options {
    fn inspect(&self) -> bool {
        self.profile == "inspection"
    }
    fn build(&self) -> bool {
        self.profile == "macos-build"
    }
    fn big(&self) -> bool {
        matches!(
            self.profile.as_str(),
            "bigint" | "full" | "macos-build" | "inspection"
        )
    }
    fn supports_vm(&self) -> bool {
        matches!(
            self.profile.as_str(),
            "bytecode" | "full" | "macos-build" | "inspection"
        )
    }
    fn parse(args: &[String]) -> Option<Self> {
        let mut args = args.iter();
        let mut o = Options {
            cmd: args.next()?.clone(),
            profile: "full".into(),
            ..Default::default()
        };
        let file = matches!(o.cmd.as_str(), "check" | "fmt" | "preview");
        if !file && !matches!(o.cmd.as_str(), "api" | "doctor") {
            return None;
        }
        while let Some(a) = args.next() {
            match a.as_str() {
                "--stdin" if file => o.stdin = true,
                "--check" if o.cmd == "fmt" => o.dry = true,
                "--json" if o.cmd != "fmt" => o.json = true,
                "--engine" if file => {
                    o.vm = match args.next()?.as_str() {
                        "ast" => false,
                        "bytecode" => true,
                        _ => return None,
                    }
                }
                "--profile" => o.profile = args.next()?.clone(),
                p if !p.starts_with('-') && file && o.path.is_empty() => o.path = p.to_string(),
                _ => return None,
            }
        }
        if file == o.path.is_empty()
            || !matches!(
                o.profile.as_str(),
                "minimal" | "full" | "bytecode" | "bigint" | "macos-build" | "inspection"
            )
        {
            return None;
        }
        Some(o)
    }
}
fn run(o: &Options) -> Result<u8, String> {
    match o.cmd.as_str() {
        "api" => {
            println!("{}", catalog::catalog(o.big(), o.build(), o.inspect()));
            return Ok(0);
        }
        "doctor" => {
            let (report, ok) = tools::doctor(o)?;
            println!(
                "{}",
                if o.json {
                    report.to_string()
                } else {
                    serde_json::to_string_pretty(&report).unwrap()
                }
            );
            return Ok(if ok { 0 } else { 3 });
        }
        _ => (),
    }
    let mut budget = tooling::LIMIT;
    let s = if o.stdin {
        tooling::bounded(io::stdin().lock(), &mut budget)?
    } else {
        tooling::source(&o.path)?
    };
    let result = analyze::analyze(o, &s);
    let status = if result.missing {
        3
    } else if result.diagnostics.is_empty() {
        0
    } else {
        1
    };
    if o.cmd == "preview" && status == 0 {
        let used = analyze::operations(o, &s, &result.memory);
        if o.json {
            println!(
                "{}",
                json!({"schema":1,"profile":o.profile,"operations":used,"executed":false,"diagnostics":[]})
            );
        } else {
            println!("Static preview · {} · {}", o.profile, used.join(", "));
        }
        return Ok(0);
    }
    if o.json {
        println!(
            "{}",
            json!({"schema":1,"file":o.path,"encoding":"utf-16","profile":o.profile,"engine":if o.vm{"bytecode"}else{"ast"},"diagnostics":result.diagnostics})
        )
    } else {
        for d in &result.diagnostics {
            let pos = &d["range"]["start"];
            eprintln!(
                "{}:{}:{} [{}] {}",
                o.path,
                pos["line"].as_u64().unwrap() + 1,
                pos["character"].as_u64().unwrap() + 1,
                d["code"].as_str().unwrap(),
                d["message"].as_str().unwrap()
            );
            if let Some(hint) = d["suggestion"].as_str() {
                eprintln!("  {hint}")
            }
        }
    }
    if status != 0 || o.cmd != "fmt" {
        return Ok(status);
    }
    let formatted = tools::format(o, &s, &result.memory)?;
    if o.dry {
        if s != formatted {
            eprintln!("{} needs formatting", o.path);
            return Ok(1);
        }
    } else if o.stdin {
        print!("{formatted}")
    } else {
        tools::replace(&o.path, &s, &formatted)?
    }
    Ok(0)
}
fn main() -> ExitCode {
    let args = env::args().skip(1).collect::<Vec<_>>();
    if args == ["--version"] {
        println!("rustic-dev {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if args == ["--help"] {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    let error = |status: u8, reason: &str| {
        if args.iter().any(|a| a == "--json") {
            println!(
                "{}",
                json!({"schema":1,"error":reason,"kind":if status==2{"usage"}else{"tool"}})
            )
        } else {
            eprintln!("{reason}")
        }
        ExitCode::from(status)
    };
    let Some(o) = Options::parse(&args) else {
        return error(2, USAGE);
    };
    match std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(move || run(&o))
    {
        Ok(worker) => match worker.join() {
            Ok(Ok(code)) => ExitCode::from(code),
            Ok(Err(e)) => error(4, &e),
            Err(_) => error(4, "Checker failed"),
        },
        Err(e) => error(4, &e.to_string()),
    }
}
