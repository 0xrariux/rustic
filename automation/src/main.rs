#![forbid(unsafe_code)]
use std::io::Write;
use std::process::ExitCode;

fn main() -> ExitCode {
    if std::env::args_os().skip(1).eq(["--version"]) {
        println!("rustic-auto {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    // Checker pools and VM stacks are caller owned, also in unoptimised builds.
    let result = std::thread::Builder::new()
        .stack_size(32 * 1024 * 1024)
        .spawn(rustic_auto::run_cli)
        .expect("start automation thread")
        .join()
        .expect("automation thread");
    match result {
        Ok(code) => code.into(),
        Err(reason) => {
            let _ = writeln!(std::io::stderr(), "automation: {reason}");
            2.into()
        }
    }
}
