//! Bounded automation host and reusable sequential sessions.
#![forbid(unsafe_code)]
#[cfg(not(unix))]
compile_error!("rustic-auto currently requires Unix file semantics");

#[cfg(feature = "macos-build")]
mod build;
#[path = "../../src/cli_diag.rs"]
mod cli_diag;
#[cfg(feature = "inspection")]
mod decimal;
#[path = "../../src/engine.rs"]
mod engine;
mod files;
mod formats;
mod host;
#[cfg(feature = "inspection")]
mod inspect;
#[cfg(any(feature = "inspection", feature = "macos-build"))]
#[path = "build/process.rs"]
mod process;
mod reader;
#[cfg(feature = "inspection")]
mod replace;
mod session;
pub use files::Grants;
#[cfg(feature = "bigint")]
pub use host::bigint::Limits as IntegerLimits;
pub use session::{Call, Completed, Engine, Event, Request, ResourceProbe, Session, Stats, Ticket};

use cli_diag::*;
use rustic_script::ast::*;
use rustic_script::check::*;
use rustic_script::diag::*;
use rustic_script::machine::{Instance, INSTANCE_INIT};
use rustic_script::platform::{HostDef, Platform, SrErr, SR_OK};
use rustic_script::{CHK_INIT, MEM_INIT, NODE_NIL};

use std::process::exit;

pub type Fallible<T> = Result<T, String>;
const USAGE: &str = "usage: rustic-auto run SCRIPT [OPTIONS] [-- ARGS...]\nSee rustic-auto --help for compiled options.";

fn help() {
    println!("rustic-auto run SCRIPT [--read NAME] [--stream NAME] [--write NAME] [-- ARGS...]");
    println!(
        "AST is the default. File grants apply to distinct leaf names in the working directory."
    );
    println!("--help  --version  --reader-profile");
    #[cfg(feature = "bytecode")]
    println!("Engine selection before --: --engine ast|bytecode");
    #[cfg(feature = "bigint")]
    println!("Integer limits for run: --big-input N --big-digits N --big-count N --big-output N --big-work N");
    #[cfg(feature = "inspection")]
    {
        println!("Experimental: inspect SCRIPT [file grants] [--tree LABEL ROOT] [--repo DIR]");
        println!(
            "  --bounded-output [--bounded-stats] [--collections] [--replace NAME | --create NAME]"
        );
        println!("  --inspection-profile  --output-profile  --collections-profile");
    }
    #[cfg(feature = "macos-build")]
    {
        println!("Experimental: preview SCRIPT | build SCRIPT --trust-project --output DIR --target DIR --tools DIR");
        println!("  [--assemble] [--read NAME] [--resource FILE] [--timeout N]  --build-profile");
    }
}

/// Entry point for the rustic-auto executable. Embedders should use Session.
#[doc(hidden)]
pub fn run_cli() -> Fallible<u8> {
    let mut args: Vec<_> = std::env::args_os()
        .map(|s| s.into_string().map_err(|_| "arguments must be UTF-8"))
        .collect::<Result<_, _>>()?;
    if args.len() == 2 && args[1] == "--help" {
        help();
        return Ok(0);
    }
    #[cfg(feature = "macos-build")]
    if args.len() == 2 && args[1] == "--build-profile" {
        println!("macos-build-v1");
        return Ok(0);
    }
    #[cfg(feature = "inspection")]
    if args.len() == 2 && args[1] == "--inspection-profile" {
        println!("inspection-v1");
        return Ok(0);
    }
    if args.len() == 2 && args[1] == "--reader-profile" {
        println!("stream-reader-v1");
        return Ok(0);
    }
    #[cfg(feature = "inspection")]
    if args.len() == 2 && args[1] == "--collections-profile" {
        println!("collections-v1");
        return Ok(0);
    }
    #[cfg(feature = "inspection")]
    if args.len() == 2 && args[1] == "--output-profile" {
        println!("bounded-output-v1");
        return Ok(0);
    }
    let tail = match args.iter().position(|a| a == "--") {
        Some(i) => args.drain(i..).skip(1).collect(),
        None => Vec::new(),
    };
    let verb = args.get(1).cloned().unwrap_or_default();
    if args.len() < 3
        || !(verb == "run"
            || (cfg!(feature = "inspection") && verb == "inspect")
            || (cfg!(feature = "macos-build") && matches!(verb.as_str(), "build" | "preview")))
    {
        return Err(USAGE.into());
    }
    // The shared engine selector handles the run grammar. Authority is chosen
    // using the original verb below, never the normalized argument.
    if verb != "run" {
        args[1] = "run".into();
    }
    let engine = engine::select(&mut args);
    #[cfg(feature = "bigint")]
    let limits = if verb == "run" {
        host::bigint::Limits::parse(&mut args)?
    } else {
        host::bigint::Limits::default()
    };
    let path = args.get(2).ok_or(USAGE)?;
    #[cfg(feature = "inspection")]
    let mut inspection = None;
    #[cfg(feature = "macos-build")]
    let mut build = None;
    let (permissions, api) = match verb.as_str() {
        #[cfg(feature = "inspection")]
        "inspect" => {
            let (access, grants) = inspect::Access::parse(&args[3..])?;
            inspection = Some(access);
            (grants, &host::INSPECT_API)
        }
        #[cfg(feature = "macos-build")]
        "build" => {
            let (project, grants) = build::Build::parse(&args[3..])?;
            build = Some(project);
            (grants, &host::BUILD_API)
        }
        #[cfg(feature = "macos-build")]
        "preview" if args.len() == 3 => (files::Grants::default(), &host::BUILD_API),
        "run" => (files::Grants::parse(&args[3..])?, &host::API),
        _ => return Err("preview accepts no grants".into()),
    };
    if tail.len() > 128 || tail.iter().map(String::len).sum::<usize>() > files::LIMIT {
        return Err("argument limit exceeded".into());
    }
    let src = files::source(path)?;
    let mut mem = Box::new(MEM_INIT);
    let mut chk = Box::new(CHK_INIT);
    if !rustic_script::check_source(&src, &mut mem, &mut chk, api) {
        #[cfg(not(feature = "bigint"))]
        if missing_bigint(&src, &mem) {
            eprintln!("automation: exact integer operations require --features bigint");
        }
        render_diags_ck(path, &src, &mem, Some((&chk, api)));
        return Ok(1);
    }
    let checked = engine::Checked {
        path,
        src: &src,
        mem,
        chk,
        api,
    };
    let mut result = Ok(0);
    checked.with_runner(engine, false, |ctx, runner| {
        if ctx.entry("main") == usize::MAX {
            result = Err("missing main()".into());
            return;
        }
        let mut host = host::Host::new(&ctx.symbols, permissions, tail);
        #[cfg(feature = "bigint")]
        {
            host.numbers = host::bigint::Budget::new(limits);
        }
        #[cfg(feature = "macos-build")]
        {
            host.build = build;
        }
        #[allow(unused_mut)]
        let mut fuel = 10_000_000;
        #[cfg(feature = "inspection")]
        {
            if let Some(s) = &inspection {
                if s.bounded {
                    host.enable_bounded(s.stats);
                    fuel = 100_000_000;
                }
            }
            host.inspection = inspection;
        }
        let outcome = ctx.execute(runner, &mut host, "main", &[], fuel);
        if outcome.status != SR_OK {
            if let Some(reason) = host.failure.take() {
                eprintln!("automation: {reason}");
            }
            // Drop all pending output and handles before the CLI reports the trap.
            drop(host);
            ctx.require_success(outcome);
        } else {
            // An automation entry returns unit. No result slots are printed.
            if !runner.result().is_empty() {
                result = Err("expected fn main() returning unit".into());
                return;
            }
            result = host.finish();
        }
    });
    result
}

#[cfg(not(feature = "bigint"))]
fn missing_bigint(src: &str, mem: &Mem) -> bool {
    mem.diags[..mem.diag_n].iter().any(|d| {
        src.get(d.span.lo as usize..d.span.hi as usize)
            .is_some_and(|s| {
                host::OPTIONAL_NAMES.contains(&s.split('(').next().unwrap_or("").trim())
            })
    })
}
#[test]
fn cli_defaults_to_ast() {
    let mut args = vec![
        "rustic-auto".to_owned(),
        "run".to_owned(),
        "entry.rs".to_owned(),
    ];
    assert!(matches!(engine::select(&mut args), engine::Engine::Ast));
}

/// Shared metadata and diagnostics for the optional editor companion.
/// No session, platform or call is created by these functions.
#[cfg(feature = "devtools")]
pub mod tooling {
    use super::*;
    pub use files::{bounded, source, LIMIT};
    pub const VERSION: &str = env!("CARGO_PKG_VERSION");
    #[cfg(feature = "macos-build")]
    pub fn build_api() -> &'static HostDef {
        &host::BUILD_API
    }
    #[cfg(feature = "inspection")]
    pub fn inspection_api() -> &'static HostDef {
        &host::INSPECT_API
    }
    pub fn api(bigint: bool) -> &'static HostDef {
        if bigint {
            &host::API
        } else {
            &host::BASIC
        }
    }
    pub fn message(src: &str, mem: &Mem, chk: &Chk, api: &HostDef, diag: Diag) -> String {
        cli_diag::message_ck(src, mem, chk, api, diag)
    }
}
