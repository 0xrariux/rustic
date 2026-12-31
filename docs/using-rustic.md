# Using Rustic in an application

A Rust host owns the storage and the functions a script can call. It can read
a file again when a rule changes and keep serving the previous checked
program until the new one passes validation. A deployment running the CLI or
an embedded application needs no Rust compiler to check and run a script.

Try the [thermostat host](../examples/embed.rs) with
`cargo run --release --example embed`. It loads [a heating rule](../examples/rules/heating.rs)
from disk and checks it once. Each call to `tick(12)` pauses at `occupied()`
until the host provides a boolean. The host gives each call a budget of
10,000 interpreter transitions. To try another setpoint, edit the rule and
run the same binary from the repository root.

## CLI reference

Use the repository root as the working directory. `cargo install --path .`
installs the local CLI with the default AST interpreter. Add `--features
bytecode` when building or installing for both engines. In that build, append
`--engine ast` or `--engine bytecode` to `run` and `bench`. A build without
bytecode rejects the engine flag. The default CLI host for `run` is `test`.

| Command after `rustic-script` | Purpose |
| --- | --- |
| `lex file.rs` | Inspect tokens and positions. |
| `ast file.rs` | Inspect the syntax tree. |
| `check file.rs none` | Check declarations, types and borrows with an empty host. |
| `run file.rs test` | Run `main()` with the `print_*` functions. |
| `bench tests/data/hvac.rs hvac 20000` | Measure repeated calls to `tick` using simulated readings. |
| `emit tests/seed/recurse.rs boot > target/recurse.img` | Produce an image for the seed toolchain. |

The available hosts are `none`, `test`, `hvac` and `boot`. A successful run
returns exit code 0, a script error 1 and incorrect CLI usage 2. Try
[Point](../examples/demo.rs) for constructors, `Self`, methods and field
access. Its assertion checks 42 and prints nothing on success.

```sh
cargo build --release
target/release/rustic-script check examples/demo.rs
target/release/rustic-script run examples/demo.rs
rustc --edition=2021 -C overflow-checks=yes examples/demo.rs -o target/demo
target/demo
```

### Compare both engines with Rust

The [readings example](../examples/errors.rs) uses `Option`, `Result` and
`?`. It requires both readings before checking for zeros. A single zero
therefore reports a missing second reading. The two Rustic runs and the
compiled program each check seven cases and exit silently on success.

```sh
cargo build --release --features bytecode
target/release/rustic-script run examples/errors.rs none --engine ast
target/release/rustic-script run examples/errors.rs none --engine bytecode
rustc --edition=2021 -C overflow-checks=yes examples/errors.rs -o target/errors-native
target/errors-native
```

For a visible result, run one step of the [simulated controller](../tests/data/hvac.rs).

```sh
target/release/rustic-script run tests/data/hvac.rs hvac --engine bytecode
```

```text
tick returned [3, 0, 1], host calls 4
```

## Embedding

The package is `rustic-script`, the crate import is `rustic_script`, and the
edition is Rust 2021. Use a path dependency on a local checkout. For example,
in an application next to the checkout, add the following dependency.

```toml
[dependencies]
rustic-script = { path = "../rustic", features = ["bytecode"] }
```

1. Define the allowed signatures in a [HostDef](../src/platform.rs). The
   position of a function in the table is its numeric ID. See the
   [built-in hosts](../src/apis.rs) and [thermostat example](../examples/embed.rs).
2. Supply `Mem` for tokens, nodes and diagnostics, and `Chk` for types,
   resolutions and values. Initialize them with `MEM_INIT` and `CHK_INIT` and
   call `check_source`. Use the diagnostics in `Mem` on failure. The example
   uses boxes supplied by the application. Reserve enough stack for
   initialization in debug builds.
3. For the AST, keep the checked data alive. Each running instance has its
   own `INSTANCE_INIT` storage. `call` looks up an entry, starts it with a
   fuel budget and calls `Platform::host_call` for each host request. To
   manage suspension yourself, resolve the entry once with `fn_find_name`,
   check the index, then call `machine::start`. On `RAN_HOST`, check the ID,
   arguments and return width. Supply the return slots to `machine::resume`.
   Repeat until `RAN_DONE` or `RAN_TRAP`. Check the result only on success.
4. For the VM, [compile to a caller-owned buffer](bytecode.md). Retain entry
   indices, any host string mapping and the source needed for diagnostics.
   Drop `Mem` and `Chk` before allocating the execution stacks. Multiple
   instances can share the immutable program. The [engine selection test](../tests/engine_selection.rs)
   contains both call paths. Neither engine restarts the script on the other one.

One slot is a `u64`. An `f32` uses the low 32 bits and `f64` uses all 64.
A 128-bit integer uses two slots, low word first. A string argument is a
string-table ID. Resolve it through `Chk::str_bytes` or a detached table on
the VM. The host must respect the checked signature and slot representation.
The fuel counters differ between engines. An AST step is a control-stack
transition, with immediate leaves evaluated inside that transition. Fuel
does not bound work in a host callback.

## Dialect limits

- Identifiers are ASCII. Type inference is single-pass with deferred numeric
  literals. Complex expressions can need annotations. Unconstrained floats
  default to `f64`. Decimal literals have a 64-significant-byte limit excluding
  suffixes and separators. Integer overflow checks also run in release builds.
- Structs with fields and enums require `Clone` and `Copy` derives. Empty
  structs may omit them. The interpreter does not model moves of non-`Copy`
  values, general lifetimes, traits, closures, heap allocation in scripts,
  `async` or `unsafe`.
- The borrow pass tracks resolved places and their projections, keeps
  arguments live through a call and distinguishes disjoint fields. Indexing
  borrows a whole container. Last textual use is extended conservatively in
  loops. Reference reassignment, ambiguous return origins and some branch
  joins are rejected. Only traceable returned borrows and selected static
  slices are supported. See the [language guide](language-m5.md) for patterns,
  error propagation and examples of rejected Rust.
- [Capacity limits](../src/lib.rs) include 65,536 tokens, 32,768 nodes, 1,024
  slots per frame and a maximum call depth of 64. The borrow pass has a bound
  of 512 live loans or locals in a scope. `--no-default-features` keeps the
  same capacities. `profile-host` remains available for compatibility.

## Bootstrap and validation

The native tests use Rust 2021 with overflow checking as an oracle for the
[covered cases](validation.md). This comparison does not imply full Rust
compatibility. The [benchmark notes](benchmarks.md) and
[VM integration review](integration-m4.md) preserve earlier measurements.

```sh
cargo check --lib --no-default-features
cargo test --workspace --release --features bytecode
cargo test fuzz_soak -- --ignored
cargo tree --edges normal,build,dev
sh self/regenerate.sh
git diff --exit-code -- self
sh scripts/check-host-bootstrap.sh
```

The host check uses Rust, Python 3 and an LP64 C compiler to build `sr0i`
under `target/`. Some internal labels refer to the seed even in this mode.
The full [Linux AMD64 bootstrap](bootstrap.md) runs `scripts/ci-bootstrap.sh`
in a clean tree with GNU tools, `bc`, Python 3, Rust and a C compiler.
The small [self-hosted programs](../self/) use reduced capacities. The
seed checker rejects borrows, floating-point literals and `f32`. Seed images
also lack support for payload enums and `?`. The seed builds `sr0i`, which
can run `sr1i` on an image. Rust builds the complete native CLI. See the
[original replay instructions](../subrust-boot/REPLAY.md).
