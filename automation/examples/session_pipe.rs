//! Experimental one-program, one-parent example. No shell or network access.
#![forbid(unsafe_code)]
use rustic_auto::{Engine, Session};
use std::io::{self, Read};

#[path = "support/transport.rs"]
mod transport;

fn main() -> Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let (path, engine) = match args.as_slice() {
        [path] => (path, Engine::default()),
        [path, flag, value] if flag == "--engine" && value == "ast" => (path, Engine::Ast),
        [path, flag, value] if flag == "--engine" && value == "bytecode" => {
            (path, Engine::Bytecode)
        }
        _ => return Err("usage: session_pipe SCRIPT [--engine ast|bytecode]".into()),
    };
    if engine == Engine::Bytecode && !cfg!(feature = "bytecode") {
        return Err("bytecode requires --features bytecode".into());
    }
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if !file.metadata().map_err(|e| e.to_string())?.is_file() {
        return Err("expected a regular script file".into());
    }
    let mut source = String::new();
    file.take((1 << 20) + 1)
        .read_to_string(&mut source)
        .map_err(|e| e.to_string())?;
    let mut session = Session::prepare(&source, "main", engine)?;
    transport::serve(io::stdin().lock(), io::stdout().lock(), engine, |call| {
        session.call(call)
    })
    .map_err(|e| e.to_string())
}
