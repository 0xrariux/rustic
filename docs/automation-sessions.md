# Call a Rustic function from Rust

Use a session when a Rust application calls the same function repeatedly. The [command-line host](automation.md) still checks and runs a single script per invocation. Both paths use the same host operations. The core library needs no additional features or dependencies.

## Embed a session

Use the `rustic-auto` package in `automation/` as a path dependency. Its Rust crate is `rustic_auto`. Enable `bytecode` or [`bigint`](automation-bigint.md) independently as needed. The default engine is always `Engine::Ast`. Explicitly requesting an unavailable VM fails before execution.

```rust
use rustic_auto::{Call, Engine, Session};

fn main() -> Result<(), String> {
    let source = "fn next(n: u64) -> u64 { n + 1 }";
    let mut session = Session::prepare(source, "next", Engine::default())?;
    for n in [1, 41] {
        let reply = session.call(Call {
            slots: vec![n],
            ..Call::default()
        })?;
        assert_eq!(reply.values, [n + 1]);
        assert_eq!(reply.version, 1);
    }
    assert!(session.reload("fn next(").is_err());
    assert_eq!(session.stats().version, 1);
    assert_eq!(session.reload("fn next(n: u64) -> u64 { n + 2 }")?, 2);
    Ok(())
}
```

One session pins one entry name, engine and host definition. Entry arguments support numeric primitives and booleans. Use canonical flattened core slots, including sign extension, low word first for 128-bit values, 0 or 1 for booleans and IEEE bits for floats. Pass strings in `Call.args` or `Call.stdin`. A response owns its output strings and flattened result slots. Host resource IDs are meaningful only within the call that created them. Keep durable state in the application and pass it back explicitly.

Each call receives a new arena, standard streams, file permissions, status and budgets. Empty stdin is a real empty input. There is no implicit read from the process. Use `Grants::parse` with pairs such as `["--read".into(), "settings.toml".into()]` in the caller's private working directory. Keep that directory stable and serialize file writers. The [CLI limits](automation.md#permissions-and-limits) apply. The maximum fuel is 10 million steps. AST and VM step counts use different units. An integer budget is per call when enabled.

On a controlled nonzero status, inspect `code` and `stderr`. Staged files and stdout are discarded. On a trap or host failure the call returns an error with the source position. The next invocation starts from a fresh entry. Replace the source only between calls. A successful reload changes the version after checking the new program and preparing any bytecode. A rejected reload leaves the active version and its statistics intact. Check the returned version before labelling output with a new rule.

## Handle a suspension

Use `Session::with_host` for an application-supplied static `HostDef` with primitive numeric or boolean parameters and results, or a unit result. This replaces the automation signatures. Call `start` with entry slots and fuel. For `Event::Host`, inspect the function index and arguments, then pass the request ticket and result slots to `resume`. Repeat until `Event::Done`. The [suspension test](../automation/tests/session.rs) demonstrates two successive requests.

Only one request can be pending. A stale ticket leaves the active request unchanged. A malformed reply with the current ticket ends the call. Use `cancel` to abandon the current request. A new call or reload while suspended fails. Dropping the session also closes a suspended worker. Cancellation does not undo external effects already performed by the application.

## Lifetime and costs

One joined Rust worker thread per session owns the checked program and reusable execution stacks. This keeps borrowed VM buffers alive without unsafe code. Calls are sequential and include a channel round trip. The worker reserves a 32 MiB stack for large compiler temporaries in debug builds. Stack reservation is separate from resident memory. Reload briefly uses two workers and two program buffers. Limit concurrent sessions in the embedding application.

AST retains the compiler pools. Bytecode preparation copies the live string table, keeps the source for diagnostics and drops both compiler pools before accepting calls. There is no global cache or disk image. `stats()` counts checks and generations for accepted program versions and reports the main buffer sizes. Pass a cloned `ResourceProbe` to observe live automation handles during tests. A completed call releases its arena before returning. Fuel bounds interpreter work. It does not impose a deadline on blocking file operations.

```sh
cargo test --offline --locked --release --manifest-path automation/Cargo.toml --features bytecode,bigint --test session -- --include-ignored --nocapture
```

For a local parent that communicates over standard streams, see the [experimental session pipe](automation-pipe.md).

### Several live sessions

Each replacement needs a new worker until the old worker has joined. For a memory-sensitive application, [share a reload gate](../automation/examples/reload_group.rs) across the sessions in one group. Hold it only during replacement. This trades concurrent preparation for a lower peak and leaves independent calls free to run. There is no global lock on reload. Count the caller threads and allocator retention separately when measuring resident memory.

```sh
cargo run --offline --locked --release --manifest-path automation/Cargo.toml --example reload_group
```

### Cancellation and blocking calls

A ticket cancels only a pending custom host request. The application owns the
operation that produces its answer. Close the input, use an I/O timeout or stop
the operation separately, then discard a late answer. A different session can
continue while the first waits. Dropping a suspended session closes the command
channel and joins the worker.

A synchronous `call` takes owned stdin text. File grants accept regular files
only. A slow filesystem read, write or sync can still block the caller. There
is no asynchronous interrupt for that path and no deadline on join. Keep file
grants out of interactive prompts. Use a supervised process for work that needs
a hard deadline. Cancellation cannot reverse an effect already performed.
