# A local session over standard streams

The [session pipe example](../automation/examples/session_pipe.rs) shows how a single parent can keep one program loaded. It is an experimental transport. Use [the Rust API](automation-sessions.md) directly for an embedded application.

Run the following offline from the repository root with the locked packages available. Each pipeline starts one process, sends two requests, closes stdin and waits for exit. Omitting `--engine` selects AST in both builds.

```sh
cargo build --manifest-path automation/Cargo.toml --release --locked --offline --example session_pipe --features experimental-pipe,bytecode,bigint
pipe=automation/target/release/examples/session_pipe
for engine in ast bytecode
do
  printf '%s\n' '{"id":1,"args":[],"stdin":"340282366920938463463374607431768211455"}' '{"id":2,"args":[],"stdin":"41"}' |
    "$pipe" examples/automation/exact/increment.rs --engine "$engine"
done
```

The first result is `340282366920938463463374607431768211456` followed by a newline. The second is `42` followed by a newline. Both use version 1. The script receives text and returns text. Its JSON number never has to pass through a JavaScript floating-point value.

## Scope

The `experimental-pipe` feature only enables this Cargo example. It adds no
command to the CLI. Building or installing the host does not install the
example. The example builds with either engine configuration and with or
without BigInt. The counter demo above requires BigInt. The example tests
exercise framing, stale IDs, forbidden fields and a script error. The parent
is responsible for deadlines and shutdown. An unavailable VM is rejected
before loading the source. Supply a trusted regular file at startup.

## Wire format

- Start the child with a trusted regular script file and a fixed engine. The entry is `main`. A build without bytecode rejects VM selection before executing anything. Startup failures go to the process stderr and terminate it.
- Use one UTF-8 JSON object per line, terminated by LF. Send only one outstanding request. Use exactly three fields, a strictly increasing positive integer `id` up to 2^53 − 1, an array `args` of up to 128 strings, and a string `stdin`. A request may contain up to 65,536 bytes before LF. Script line breaks are escaped inside strings.
- Every response is one line, up to 1 MiB before LF. It includes `engine` and `status`. For `ok` or `exit`, inspect `id`, `version`, `code`, `stdout` and `stderr`. For `error`, inspect `id` and `diagnostic`. The script cannot write directly to the control stream. A trap or oversized response consumes the request ID. The next valid request gets fresh host state.
- Bad JSON, unsupported fields and invalid or repeated IDs produce `protocol` with a null ID. A complete invalid line is skipped. A partial final frame or an oversized frame produces one protocol error and closes the stream. EOF at a frame boundary ends the child normally. No request can choose a script, change the engine, grant files or launch a command.
- The parent owns the pipes. Close stdin and wait for exit, drain stdout and stderr, and enforce a deadline. On timeout, early close or a mismatched reply, reject the outstanding request and terminate and reap the child. Never replay a request automatically. An asynchronous API requires an explicit change to a synchronous caller.

Use the same [host limits](automation.md#permissions-and-limits) as the CLI. This example has no file grants, network listener, background installation or hot reload. Its lifetime follows the parent's input stream. A parent crash closes the pipe after inherited handles are released. A running request can finish or consume its step budget before the child observes EOF.
