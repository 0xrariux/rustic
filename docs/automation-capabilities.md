# Capabilities and limits

The reference executable is `rustic-auto 0.2.0` built with `bytecode,bigint`.
The bare Cargo build enables neither feature. The default engine in both
builds is AST. The caller grants access before `--`. An argument after that
delimiter is only data. A compiled function, catalogue entry or positive
profile probe never grants access to a file or tool.

## Commands and interfaces

| Interface | Status and build | Caller action and default | Limits and evidence |
| --- | --- | --- | --- |
| `run SCRIPT`, `--help`, `--version` | Stable, all builds | CLI, no data files by default | Unit entry, UTF-8. See `cli::help_and_probes_describe_this_build_only` and `shared_report` |
| `--engine ast`, `--engine bytecode` | Stable selector in bytecode builds | Explicit VM, no fallback on failure | Compile before effects. See `no_effect_before_engine_selection` and `tests/engine_selection.rs` |
| `--reader-profile` | Stable, all current builds | Probe for `stream-reader-v1`, no grant | One stream at a time. See `reader::permissions_and_invocation_lifetimes` |
| `--big-input`, `--big-digits`, `--big-count`, `--big-output`, `--big-work` | Optional stable, bigint | Positive integer for each override on run | [Integer defaults and ceilings](automation-bigint.md). See `exact_limits_are_checked_before_publishing` |
| `Session` load, call, reload, suspend and resume | Optional Rust API, experimental compatibility | Embedder chooses host and grants per call | [Lifetimes and budgets](automation-sessions.md). See `tests/session.rs` including `soak_session` |
| `session_pipe` | Experimental example, experimental-pipe | Explicit parent, no file grants | [Wire protocol](automation-pipe.md). Transport tests in the example |
| `inspect`, `--inspection-profile` | Experimental, inspection | Separate verb, opt-in trees and repository | Trusted stationary tree only. See `inspection::no_implicit_tree_reads` |
| `--output-profile`, `--bounded-output`, `--bounded-stats` | Experimental, inspection | Explicit inspect option, stats off | [Bounded profile](automation-bounded.md). See `bounded::explicit_profile_both_engines` |
| `--collections-profile`, `--collections` | Experimental, inspection | Both collection and bounded grants | [Ownership and failure](automation-cells.md). See `replay_option_model_and_refusals` and `session_drop_full_or_aborted` |
| `--replace`, `--create` | Experimental, inspection on macOS | Exclusive name with bounded output | [Cooperating writers only](automation-replacement.md). See `replacement::explicit_commit_and_preserved_permissions`. External writes can be lost between the last check and rename |
| `preview`, `build`, `--build-profile` | Experimental, macos-build | Preview has no tools. Build requires trusted project, output, target and tools | [Build assumptions](../examples/automation/macos/README.md). See `tests/build.rs`. Packaging real apps remains outside qualification |
| `rustic-dev check`, `preview`, `api`, `doctor`, `fmt` | Optional companion 0.2.1, separate workspace | Static analysis by default, Doctor probes the selected host, formatting needs rustfmt | [Schema 1, UTF-16 ranges](../devtools/README.md). See `devtools/tests/commands.rs` |
| VS Code extension 0.2.0 | Separate source, optional | Explicit installation, workspace trust, manual run | Node test double in `devtools/vscode/test/unit.js`. Desktop verification pending |
| `rustic-script` CLI and core | Independent 0.1.1, Rust 1.74 | Caller-owned memory and API, AST default, VM optional | [Language and pool limits](automation-core.md#dialect-limits). See `tests/bytecode.rs`, `language_m5.rs` |

## Operation registry

Each row names a compiled operation and its additional requirements.
**Base** means the stable run interface with the [ordinary limits](automation.md#permissions-and-limits).
Standard streams and argv are present without extra options. File grants start empty.
An operation on a handle requires a live value from this invocation. Read-only
block and cell views have shorter lifetimes. All optional experimental profiles
are absent from the reference executable. The last column identifies the
relevant test family under `automation/tests` or the named unit test. The
companion tests also check registry signatures. Coverage of a signature alone
does not qualify an experimental operation for production.

- **R** adds the [reader budgets](automation-reader.md#bounds) and a single stream grant at open.
- **B** adds the [BigInt limits](automation-bigint.md). Exact integers and finite decimal operations are separate APIs.
- **I** requires inspect. It allows up to four tree grants, 128 MiB of inspection input and 2,048 inspection actions in the ordinary profile. **D** adds 112-byte decimal input and 28 significant digits per operation.
- **T** requires [bounded output](automation-bounded.md). **C** also requires [cells](automation-cells.md#accounting), with positions 0 through 262143. An empty string may occupy a position. A successful put consumes all writable aliases. Taking an absent value traps.
- **W** adds one [macOS destination](automation-replacement.md). Only cooperating writers share the lock.
- **M** uses the separate [macOS profile](../examples/automation/macos/README.md). Its catalogue is checked statically. Never grant a build to untrusted code.

| Signature | Status and feature | Additional authority | Bounds | Test family |
| --- | --- | --- | --- | --- |
| `arg_count() → usize` | stable, all | argv | Base | cli |
| `arg(usize) → Text` | stable, all | argv | Base | cli |
| `stdin_text() → Text` | stable, all | stdin | Base | cli |
| `read_file(&str) → Text` | stable, all | --read NAME | Base | cli |
| `write_file(&str, Text) → ()` | stable, all | --write NAME | Base | cli |
| `stdout(Text) → ()` | stable, all | stdout | Base | cli |
| `stderr(Text) → ()` | stable, all | stderr | Base | cli |
| `status(usize) → ()` | stable, all | none | Base | cli |
| `text(&str) → Text` | stable, all | none | Base | cli |
| `push(Text, &str) → ()` | stable, all | none | Base | cli |
| `append(Text, Text) → ()` | stable, all | none | Base | cli |
| `same(Text, &str) → bool` | stable, all | none | Base | cli |
| `starts(Text, &str) → bool` | stable, all | none | Base | cli |
| `equal(Text, Text) → bool` | stable, all | none | Base | cli |
| `trim(Text) → Text` | stable, all | none | Base | cli |
| `byte_len(Text) → usize` | stable, all | none | Base | cli |
| `char_len(Text) → usize` | stable, all | none | Base | cli |
| `char_at(Text, usize) → usize` | stable, all | none | Base | cli |
| `substr(Text, usize, usize) → Text` | stable, all | none | Base | cli |
| `valid_int(Text) → bool` | stable, all | none | Base | cli |
| `integer(Text) → i64` | stable, all | none | Base | cli |
| `decimal(i64) → Text` | stable, all | none | Base | cli |
| `rounded(f64, usize) → Text` | stable, all | none | Base | cli |
| `float_text(f64) → Text` | stable, all | none | Base | cli |
| `lines(Text) → Rows` | stable, all | none | Base | cli |
| `csv_rows(Text) → Rows` | stable, all | none | Base | cli |
| `row_count(Rows) → usize` | stable, all | none | Base | cli |
| `columns(Rows, usize) → usize` | stable, all | none | Base | cli |
| `field(Rows, usize, usize) → Text` | stable, all | none | Base | cli |
| `toml_string(Text, &str, &str) → Text` | stable, all | none | Base | cli |
| `json_quote(Text) → Text` | stable, all | none | Base | cli |
| `json_parse(Text) → Json` | stable, all | none | Base | cli |
| `json_key(Json, &str) → Json` | stable, all | none | Base | cli |
| `json_item(Json, usize) → Json` | stable, all | none | Base | cli |
| `json_count(Json) → usize` | stable, all | none | Base | cli |
| `json_i64(Json) → i64` | stable, all | none | Base | cli |
| `json_float(Json) → f64` | stable, all | none | Base | cli |
| `json_fractional(Json) → bool` | stable, all | none | Base | cli |
| `json_string(Json) → Text` | stable, all | none | Base | cli |
| `json_bool(Json) → bool` | stable, all | none | Base | cli |
| `json_null(Json) → bool` | stable, all | none | Base | cli |
| `reader_open(&str, &str) → Reader` | stable, all | --stream NAME | R | reader |
| `reader_next(Reader) → usize` | stable, all | none | R | reader |
| `reader_block(Reader) → Text` | stable, all | none | R | reader |
| `reader_close(Reader) → ()` | stable, all | none | R | reader |
| `big_parse(Text) → Big` | stable, bigint | none | B | cli (exact) |
| `big_json(Json) → Big` | stable, bigint | none | B | cli (exact) |
| `big_text(Big) → Text` | stable, bigint | none | B | cli (exact) |
| `big_from_i128(i128) → Big` | stable, bigint | none | B | cli (exact) |
| `big_from_u128(u128) → Big` | stable, bigint | none | B | cli (exact) |
| `big_i128(Big) → i128` | stable, bigint | none | B | cli (exact) |
| `big_u128(Big) → u128` | stable, bigint | none | B | cli (exact) |
| `big_cmp(Big, Big) → i64` | stable, bigint | none | B | cli (exact) |
| `big_add(Big, Big) → Big` | stable, bigint | none | B | cli (exact) |
| `big_sub(Big, Big) → Big` | stable, bigint | none | B | cli (exact) |
| `big_mul(Big, Big) → Big` | stable, bigint | none | B | cli (exact) |
| `big_div(Big, Big) → Big` | stable, bigint | none | B | cli (exact) |
| `big_rem(Big, Big) → Big` | stable, bigint | none | B | cli (exact) |
| `object_keys(Json) → Rows` | experimental, inspection | inspection · memory only | I | inspection + catalogue |
| `object_get(Json, Text) → Json` | experimental, inspection | inspection · memory only | I | inspection + catalogue |
| `object_has(Json, &str) → bool` | experimental, inspection | inspection · memory only | I | inspection + catalogue |
| `dec_add(Text, Text) → Text` | experimental, inspection | inspection · memory only | D | tie_sign_scale_and_carry |
| `dec_sub(Text, Text) → Text` | experimental, inspection | inspection · memory only | D | tie_sign_scale_and_carry |
| `dec_mul(Text, Text) → Text` | experimental, inspection | inspection · memory only | D | tie_sign_scale_and_carry |
| `dec_div(Text, Text) → Text` | experimental, inspection | inspection · memory only | D | tie_sign_scale_and_carry |
| `dec_cmp(Text, Text) → i64` | experimental, inspection | inspection · memory only | D | tie_sign_scale_and_carry |
| `dec_round(Text, usize) → Text` | experimental, inspection | inspection · memory only | D | tie_sign_scale_and_carry |
| `dec_ceil(Text) → Text` | experimental, inspection | inspection · memory only | D | tie_sign_scale_and_carry |
| `json_equal(Json, Json) → bool` | experimental, inspection | inspection · memory only | I | inspection + catalogue |
| `tree_read(&str, Text) → Text` | experimental, inspection | --tree LABEL ROOT, read access | I | inspection + catalogue |
| `tree_list(&str, &str, &str) → Rows` | experimental, inspection | --tree LABEL ROOT, read access | I | inspection + catalogue |
| `tree_file(&str, Text) → bool` | experimental, inspection | --tree LABEL ROOT, read access | I | inspection + catalogue |
| `sha256_lines(&str, Text) → Rows` | experimental, inspection | --tree LABEL ROOT, read access | I | inspection + catalogue |
| `byte_matches(&str, Text, &str) → usize` | experimental, inspection | --tree LABEL ROOT, read access | I | inspection + catalogue |
| `captures(Text, &str) → Rows` | experimental, inspection | inspection · memory only | I | inspection + catalogue |
| `repo_head(&str) → Text` | experimental, inspection | --repo DIR, Git read access | I | inspection + catalogue |
| `repo_changes(&str) → Json` | experimental, inspection | --repo DIR, Git read access | I | inspection + catalogue |
| `replace_text(Text, &str, &str) → Text` | experimental, inspection | inspection · memory only | I | inspection + catalogue |
| `separated(Text, &str) → Rows` | experimental, inspection | inspection · memory only | I | inspection + catalogue |
| `table_new() → Table` | experimental, inspection | --bounded-output | T | bounded |
| `table_cell(Table, usize, usize) → Text` | experimental, inspection | --bounded-output | T | bounded |
| `table_get(Table, usize, usize) → usize` | experimental, inspection | --bounded-output | T | bounded |
| `table_set(Table, usize, usize, usize) → ()` | experimental, inspection | --bounded-output | T | bounded |
| `table_index(Table, Text, usize) → usize` | experimental, inspection | --bounded-output | T | bounded |
| `spool_new() → Spool` | experimental, inspection | --bounded-output | T | bounded |
| `spool_push(Spool, &str) → ()` | experimental, inspection | --bounded-output | T | bounded |
| `spool_append(Spool, Text) → ()` | experimental, inspection | --bounded-output | T | bounded |
| `spool_copy(Spool, Spool) → ()` | experimental, inspection | --bounded-output | T | bounded |
| `spool_equal(Spool, Spool) → bool` | experimental, inspection | --bounded-output | T | bounded |
| `spool_emit(Spool) → ()` | experimental, inspection | --bounded-output | T | bounded |
| `writer_open(&str) → Writer` | experimental, inspection | --bounded-output, --replace NAME or --create NAME | W | replacement |
| `writer_spool(Writer, Spool) → ()` | experimental, inspection | --bounded-output, --replace NAME or --create NAME | W | replacement |
| `writer_commit(Writer) → ()` | experimental, inspection | --bounded-output, --replace NAME or --create NAME | W | replacement |
| `cells_new() → Cells` | experimental, inspection | --bounded-output, --collections, --collections-profile = collections-v1 | C | cells |
| `cells_has(Cells, usize) → bool` | experimental, inspection | --bounded-output, --collections, --collections-profile = collections-v1 | C | cells |
| `cells_view(Cells, usize) → Text` | experimental, inspection | --bounded-output, --collections, --collections-profile = collections-v1 | C | cells |
| `cells_put(Cells, usize, Text) → ()` | experimental, inspection | --bounded-output, --collections, --collections-profile = collections-v1 | C | cells |
| `cells_take(Cells, usize) → Text` | experimental, inspection | --bounded-output, --collections, --collections-profile = collections-v1 | C | cells |
| `cells_swap(Cells, usize, usize) → ()` | experimental, inspection | --bounded-output, --collections, --collections-profile = collections-v1 | C | cells |
| `object_keys(Json) → Rows` | experimental, macos-build | preview or build · memory only | M | build + catalogue |
| `object_get(Json, Text) → Json` | experimental, macos-build | preview or build · memory only | M | build + catalogue |
| `object_has(Json, &str) → bool` | experimental, macos-build | preview or build · memory only | M | build + catalogue |
| `build_preview() → bool` | experimental, macos-build | preview or build · memory only | M | build + catalogue |
| `toml_object(Text) → Json` | experimental, macos-build | preview or build · memory only | M | build + catalogue |
| `cargo_sources() → Rows` | experimental, macos-build | --trust-project, --tools DIR, --target DIR, Cargo and trusted project code | M | build + catalogue |
| `checkout_clean(&str, usize, Text) → bool` | experimental, macos-build | --trust-project, Git read access | M | build + catalogue |
| `git_revision() → Text` | experimental, macos-build | --trust-project, Git read access | M | build + catalogue |
| `cargo_tests(&str, Text, &str, &str) → Text` | experimental, macos-build | --trust-project, --tools DIR, --target DIR, Cargo and trusted project code | M | build + catalogue |
| `cargo_binary(&str, Text, bool) → Json` | experimental, macos-build | --trust-project, --tools DIR, --target DIR, Cargo and trusted project code | M | build + catalogue |
| `bundle_begin(&str) → ()` | experimental, macos-build | --trust-project, --output DIR | M | build + catalogue |
| `plist_text(&str, Text) → ()` | experimental, macos-build | --trust-project, --output DIR | M | build + catalogue |
| `plist_bool(&str, bool) → ()` | experimental, macos-build | --trust-project, --output DIR | M | build + catalogue |
| `bundle_field(&str, Text) → ()` | experimental, macos-build | --trust-project, --output DIR | M | build + catalogue |
| `bundle_copy(&str, &str) → ()` | experimental, macos-build | --trust-project, --output DIR, --resource FILE | M | build + catalogue |
| `bundle_icon(&str, &str) → ()` | experimental, macos-build | --trust-project, --output DIR, --resource FILE | M | build + catalogue |
| `bundle_seal() → ()` | experimental, macos-build | --trust-project, --output DIR, local ad hoc signing | M | build + catalogue |
