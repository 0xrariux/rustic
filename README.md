<p align="center">
  <img src="assets/brand/rustic.png" width="96" alt="">
</p>

# Rustic

Rustic is a statically typed scripting language based on a subset of Rust.
With the `rustic-auto` host installed, you can filter CSV records, check settings
and write JSON reports. Edit the rule in a script and run it again with the same executable.

## Try a CSV report

Start at the root of the extracted source package on Unix. You need Rust 1.85
or newer, Cargo and a system linker for the initial build. The source archive
contains its dependencies. In a Git checkout, populate the locked Cargo cache
first. Use Cargo’s default target directory for this walkthrough.

```sh
cargo build --frozen --release --manifest-path automation/Cargo.toml --features bytecode,bigint
```

The [input](examples/automation/quick.csv) has two stations and no header.

```csv
north,10
south,17
```

The [script](examples/automation/report.rs) counts readings of at least 10 and
adds them up. Both files are included. Run this whenever the rule or data changes.

```sh
./automation/target/release/rustic-auto run examples/automation/report.rs < examples/automation/quick.csv
```

The program writes this line to standard output, including a final newline.
The terminal prompt and Cargo’s build messages are separate.

```json
{"count":2,"total":27}
```

Change just the second reading from 17 to 19. This command makes the change
in the input stream and leaves the file intact.

```sh
sed 's/17/19/' examples/automation/quick.csv | ./automation/target/release/rustic-auto run examples/automation/report.rs
```

```json
{"count":2,"total":29}
```

An invalid reading produces `expected station,integer` on standard error,
no report and exit status 2. Try it separately.

```sh
./automation/target/release/rustic-auto run examples/automation/report.rs < examples/automation/invalid.csv
```

### The complete program

Change `>=` to `>` in `accept` to exclude the reading of 10. Run the original
command again. Only the reading of 17 qualifies. No compiler is needed.

```rust
// Input columns are station and integer reading. No header.
fn accept(reading: i64, threshold: i64) -> bool {
    reading >= threshold
}

fn fail(message: &str) {
    stderr(text(message));
    status(2);
}

fn main() {
    let mut threshold = 10i64;
    if arg_count() != 0 {
        if arg_count() != 1 || !valid_int(arg(0)) {
            fail("expected one integer threshold\n");
            return;
        }
        threshold = integer(arg(0));
    }
    let table = csv_rows(stdin_text());
    let mut i = 0usize;
    let mut total = 0i64;
    let mut count = 0i64;
    while i < row_count(table) {
        if columns(table, i) != 2 || !valid_int(field(table, i, 1)) {
            fail("expected station,integer\n");
            return;
        }
        let value = integer(field(table, i, 1));
        if accept(value, threshold) {
            total += value;
            count += 1;
        }
        i += 1;
    }
    let report = text("{\"count\":");
    append(report, decimal(count));
    push(report, ",\"total\":");
    append(report, decimal(total));
    push(report, "}\n");
    stdout(report);
}
```

## Next steps

- [Choose an engine, pass arguments and grant files](docs/automation.md).
- [Read larger inputs](docs/automation-reader.md) or [use exact integers](docs/automation-bigint.md).
- [Check the language subset, embedding example and benchmarks](docs/automation-core.md).
- [Reuse a session](docs/automation-sessions.md) or [build the optional developer tools](devtools/README.md).
- [Check capabilities and limits](docs/automation-capabilities.md) and [migrate from v0.1.0](release/v0.2.0.md).

To report a bug, include a minimal script, the command, expected output and actual result.

## License

Rustic is a fork of [Subrust](https://github.com/orbitalhigh/subrust).
The core is available under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE).
See [NOTICE](NOTICE) for third-party credits.
