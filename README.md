<p align="center">
  <img src="assets/brand/rustic.png" width="132" height="132" alt="">
</p>
<h1 align="center">Rustic</h1>
<p align="center"><strong>Embeddable scripting for Rust</strong></p>
<p align="center">
  <a href="#quick-start">Quick start</a> ·
  <a href="#choosing-an-engine">Engines</a> ·
  <a href="#performance">Performance</a> ·
  <a href="#language-coverage">Language</a>
</p>

Rustic runs a small, statically typed subset of Rust so you can change a control
rule in a `.rs` file without rebuilding your application. When the file is a
standalone Rust program, you can test the same logic with `rustc`.

The `rustic_script` core is `no_std`, uses caller-provided storage, forbids
unsafe code and has no Cargo dependencies. The `rustic-script` CLI handles
files and provides example hosts.

**v0.1.0 is experimental.** The embedding API, supported syntax and bytecode
format may change. Pin the revision you use.

## Quick start

From the repository root, build the CLI with Rust 1.74 or newer. This build
includes both engines. The AST interpreter remains the default.

```sh
cargo build --release --features bytecode
target/release/rustic-script run examples/errors.rs none --engine ast
target/release/rustic-script run examples/errors.rs none --engine bytecode
```

Here, `none` selects a host with no registered functions. Both commands check
seven assertions and exit successfully **without printing anything**. The same
[example](examples/errors.rs) runs as a native Rust program.

```sh
rustc --edition=2021 -C overflow-checks=yes examples/errors.rs -o target/errors-native
target/errors-native
```

### What the script does

A pair of readings must be present before either reading is checked for zero.
The first missing value makes `?` return `None` from `pair`.

```rust
fn at(xs: &[u64], i: usize) -> Option<u64> {
    if i < xs.len() { Some(xs[i]) } else { None }
}

fn pair(xs: &[u64]) -> Option<(u64, u64)> {
    let a = at(xs, 0)?;
    let b = at(xs, 1)?;
    Some((a, b))
}
```

These are the values returned by `report` inside the script.

| Input | `report` | Meaning |
| --- | --- | --- |
| `[20, 22]` | `(0, 42)` | Both readings are valid. The sum is 42. |
| `[0]` | `(1, 0)` | The second reading is missing, so validation of the first never starts. |
| `[7, 0]` | `(2, 1)` | Both readings are present. The zero is at index 1. |

## Choosing an engine

| Engine | Selection | When to try it |
| --- | --- | --- |
| AST interpreter | Default in every build. The dual-engine CLI also accepts `--engine ast`. | Check or run a rule during development. |
| Bytecode VM | Build with `--features bytecode` and select `--engine bytecode`. | Prepare a program once and call it repeatedly from the host. |

Both engines check the source before execution. If the requested engine cannot
run a script, Rustic reports an error. It never silently switches engines.

### Calling the host

The [HVAC controller](tests/data/hvac.rs) runs one control step against the
CLI's simulated heating and cooling system.

```sh
target/release/rustic-script run tests/data/hvac.rs hvac --engine bytecode
```

```text
tick returned [3, 0, 1], host calls 4
```

### Embedding a rule

Try [a small Rust host](examples/embed.rs) that loads the
[decision rule](tests/data/decisions.rs) once. At 12 °C, the host supplies two
different occupancy readings.

```sh
cargo run --release --example embed
```

```text
occupied=true adjustment=7
occupied=false adjustment=0
```

The host declares `occupied() -> bool` in a `HostDef`, provides the checking
buffers and starts each call with a budget of 10,000 transitions. On `RAN_HOST`
it checks the request and resumes the interpreter with the answer. For
synchronous calls, `rustic_script::call` drives this loop for a `Platform`.
With the VM, you can release the parsing and checking buffers after preparing
the program. See [embedding and CLI details](docs/using-rustic.md) and
[bytecode and memory ownership](docs/bytecode.md).

## Performance

How much does one HVAC tick cost? The [comparative study](docs/benchmark-concurrents-m5.md)
replayed the same 1,584 tick inputs and checked the output states and host
traces against compiled Rust. Each cell gives the medians of **two separate
campaigns**, A / B, with 21 paired blocks each on an Apple M5, macOS ARM64,
release builds. Times are rounded.

| Engine | Script preparation (µs) | First result from a fresh engine (µs) | Warm tick (ns) |
| --- | ---: | ---: | ---: |
| Rust, compiled reference | N/A | 0.42 / 0.33 | 15.0 / 15.0 |
| Rustic AST | 307 / 307 | 312 / 311 | 402 / 402 |
| Rustic VM | 327 / 322 | 329 / 324 | 206 / 206 |
| Rhai AST 1.28.0 | 121 / 124 | 329 / 337 | 1,212 / 1,226 |
| Rune 0.14.2 | 310 / 310 | 2,143 / 2,179 | 556 / 566 |
| Mimas 0.4.0 | 1,214 / 1,223 combined | 1,221 / 1,229 | 400 / 399 |
| Lua 5.5.1 | 51 / 50 | 110 / 109 | 299 / 301 |

**Separate control.** Rhai Grain 1.28.0 took 173 / 173 µs to prepare,
384 / 379 µs to the first result and 965 / 963 ns per warm tick.

The first result includes initialization, preparation and the first call.
The source is already in memory. Mimas combines initialization and preparation.
The native program is already compiled. Warm times include the host boundary.
Ports use each engine's own value representation and pass the fields the
controller reads. The test supplies each starting state independently.

Lua returned the first result sooner and still took less total time for
1,000 ticks from a fresh engine. Rustic VM took less time per tick once warm.
Lua was also faster on the integer and floating-point loops. The separate
[internal measurements](docs/m5/performance.md) use the original CLI and
different workloads. To regenerate the comparative tables and charts from
[recorded data](benchmarks/competitive/results/) with Python 3.10 or newer, run

```sh
python3 benchmarks/competitive/run.py report --input benchmarks/competitive/results
```

The [benchmark workspace](benchmarks/competitive/README.md) has its own Cargo
lockfile, toolchain requirements and dependencies. The study measured the
engine at `ade375a`, before the public version number was set.

## Language coverage

The [language guide](docs/language-m5.md) covers positional enum variants,
nested patterns, built-in `Option` and `Result`, and early returns with `?`.
The dialect also supports structs, tuples, arrays, slices, selected references
and 128-bit integers.

User-defined generics, named fields in enum variants and implicit error
conversions through `From` are outside this release. Some valid Rust borrow
patterns and complex matches are rejected. The [bootstrap toolchain](docs/bootstrap.md)
supports a smaller subset. See [limits and tooling](docs/using-rustic.md).

## Testing and contributing

```sh
cargo test
cargo test --features bytecode
```

See the [validation matrix](docs/m5/validation.log) and
[release checks](release/README.md). If you find a difference between the
engines, include a minimal script, the command, your platform, the revision
and the expected and actual results. For standalone examples, include the
native Rust result when possible.

## Origins and license

Rustic is a fork of [Subrust](https://github.com/orbitalhigh/subrust).
It builds on Subrust's interpreter, static checks and bootstrap work.
Subrust was developed in part for the first issue of
[Orbital High](https://orbitalhigh.com).

The core is available under either the [MIT license](LICENSE-MIT) or the
[Apache License 2.0](LICENSE-APACHE). The vendored bootstrap tools and
[Space Grotesk fonts](design/brand/fonts/OFL.txt) retain their own licenses.
See [NOTICE](NOTICE) for attribution and third-party notices.
