# A first command-line script

Use the optional `rustic-auto` host to move a small Python command or a JavaScript rule into a file you can edit at runtime. Start from a checkout containing the [automation package](../automation/Cargo.toml). The v0.1.0 tag predates this tool.

To call the same function repeatedly from Rust, try the [session API](automation-sessions.md).

See [bounded collections and output](automation-bounded.md) for the opt-in inspection profile.

For larger UTF-8 files, see the [sequential reader and example](automation-reader.md). Check for the capability with `rustic-auto --reader-profile`.

## Run the report

Build once on Unix with Rust 1.85 or newer. The first build needs the locked Cargo packages. The core library still builds independently with Rust 1.74 and no dependencies. The resulting executable runs without Cargo, Node or Python.

From the repository root, run these commands in the same shell.

```sh
cargo build --manifest-path automation/Cargo.toml --release --locked --features bytecode,bigint
auto="$PWD/automation/target/release/rustic-auto"
demo="$PWD/examples/automation"
work=$(mktemp -d)
"$auto" run "$demo/report.rs" --engine ast < "$demo/readings.csv" > "$work/ast.json"
"$auto" run "$demo/report.rs" --engine bytecode < "$demo/readings.csv" > "$work/vm.json"
cmp "$demo/expected.json" "$work/ast.json"
cmp "$demo/expected.json" "$work/vm.json"
cat "$work/ast.json"
```

[The rule](../examples/automation/report.rs) accepts integer readings of at least 10. Only 10 and 17 qualify. The two comparisons check the exact output, including the final newline.

```json
{"count":2,"total":27}
```

Try an empty stream, a new parameter, a change to the rule and a malformed row.

```sh
"$auto" run "$demo/report.rs" </dev/null
"$auto" run "$demo/report.rs" -- 17 < "$demo/readings.csv"
sed 's/reading >= threshold/reading > threshold/' "$demo/report.rs" > "$work/strict.rs"
"$auto" run "$work/strict.rs" --engine bytecode < "$demo/readings.csv"
"$auto" run "$demo/report.rs" < "$demo/invalid.csv" || echo "exit $?"
```

An empty stream yields a count and total of zero. Both changes select only 17, without a rebuild. The last command prints `expected station,integer` to stderr and exits with code 2. The script leaves stdout empty.

AST is the default. A build without `--features bytecode` accepts no engine option. A VM error never switches execution to AST. Each invocation checks and prepares the script afresh.

For counts or intermediate products beyond `u128`, enable the optional [exact integer operations](automation-bigint.md).

## Write a script

Save the following as `$work/names.rs`. It reads one JSON object per line. Try it with `printf '%s\n' '{"name":"Café"}' | "$auto" run "$work/names.rs" -- names`.

```rust
fn main() {
    if arg_count() != 1 || !same(arg(0), "names") {
        stderr(text("expected names\n"));
        status(2);
        return;
    }
    let input = lines(stdin_text());
    let mut i = 0usize;
    while i < row_count(input) {
        let obj = json_parse(field(input, i, 0));
        stdout(json_quote(json_string(json_key(obj, "name"))));
        stdout(text("\n"));
        i += 1;
    }
}
```

Place script arguments after `--`. Indices start at zero. Use `&str` for literals. `Text`, `Rows` and `Json` are typed handles owned by one run. Copies share the same underlying value. For example, `push` changes the text seen through every copy. Never store a handle for later use.

| Task | Calls |
| --- | --- |
| Read and write | `arg_count()`, `arg(i)`, `stdin_text()` once, `read_file("in")`, `write_file("out", value)`, `stdout(value)`, `stderr(value)`, `status(code)` |
| Build text | `text("literal")`, `push(value, "literal")`, `append(value, other)`, `trim(value)` |
| Compare and slice | `same(value, "literal")`, `starts(value, "prefix")`, `equal(value, other)`, `byte_len(value)`, `char_len(value)`, `char_at(value, i)`, `substr(value, start, end)` |
| Convert | `valid_int(value)`, `integer(value)` for i64, `decimal(n)`, `float_text(x)`, `rounded(x, places)` for finite f64 and 0–15 decimal places |
| Read records | `lines(value)` or `csv_rows(value)`, then `row_count(rows)`, `columns(rows, i)`, `field(rows, i, j)` |
| Read JSON | `json_parse(value)`, `json_key(obj, "key")`, `json_item(array, i)`, `json_count(array)`, `json_null(v)`, `json_bool(v)`, `json_string(v)`, `json_i64(v)`, `json_float(v)`, `json_fractional(v)` |
| Encode or read settings | `json_quote(value)` escapes a string with quotes. `toml_string(value, "table", "key")` reads one string. |

Character offsets count Unicode scalar values. The end is exclusive. CSV uses comma separators, double quotes, variable widths, no header and skips empty records. Check the column count in the script. Keep exact amounts in integers. Use explicit conversions and check the range before doing arithmetic. The [signature table](../automation/src/host.rs) lists all calls.

## Permissions and limits

The caller selects a trusted script and a private working directory. Standard streams are available. No subprocess, network or environment API is provided. Grant each data file explicitly, for example with `--read in.json --write out.json` before `--`. Names must be unique regular file names in the working directory. Absolute paths, separators, traversal, special files and symlinks are refused. Keep other writers out of this directory.

The host stages files until success and replaces each destination by rename. It attempts rollback if a later rename fails. This provides no crash-proof transaction across multiple files or streams. An existing output may be replaced. Shell redirection opens its target before the script starts.

Each run allows 128 arguments (1 MiB total), 16 grants, 1 MiB of UTF-8 source, 1 MiB of combined data input, 1 MiB of combined output, 32,768 handles, 8 MiB of accounted resource storage, 32 Mi units of host work and 10 million execution steps. Parsers have additional limits. These counters do not bound process RSS or time spent waiting for input.

## Check a migration

Capture the old command on a disposable directory. Compare exit status, both streams and all written files. For an imported module, also compare return types, exceptions, mutations and caller tests. An adapter keeps its original runtime and starting a process per call can be expensive.

Return from `main` after `status(1)` or another nonzero code. This retains stderr and discards buffered stdout and files. Host errors such as a missing JSON key, a denied read or an exhausted budget stop execution. Check stderr for the cause and source location. For formats that must reproduce another runtime's diagnostics, keep the old command until those cases agree.

Run `cargo test --manifest-path automation/Cargo.toml --locked --features bytecode` to exercise both engines.

### Replacing a file-based command

Grant an input by its exact name and run in a private directory. For example, a script can read a setting with `toml_string(read_file("settings.toml"), "report", "label")` after the caller supplies `--read settings.toml`. A malformed document, a missing table, a missing key and a value of the wrong type produce distinct diagnostics. Treat a domain rejection separately. Use `stderr`, `status` and an immediate return for its exact message.

Capture failures with existing destination files in place. If an old shell command uses `> report.json`, the shell truncates that file even when the program fails. Use a fresh scratch path and copy the successful result into place if the caller must keep an earlier report. Test the surrounding command too. A standalone executable does not remove a runtime needed by other steps in a workflow.
