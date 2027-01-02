# Check a bundle size from the CLI or a Rust app

Your web app’s JavaScript bundle must stay at or below 500 kB. Let’s check
that rule with two sample sizes.

### Build the CLI once

Start in the root of the source archive with Rust 1.74 or newer and Cargo.

```sh
cargo build --frozen --release
```

### Run the check

Save this as `size.rs` in the repository root.

```rust
fn fits_budget(size_kb: u64) -> bool {
    size_kb <= 500
}

fn main() {
    assert!(fits_budget(420), "Bundle too large");
}
```

Use `none` because the script needs no functions from a host application.

```sh
./target/release/rustic-script run size.rs none && echo "Size check passed"
```

At **420 kB**, `fits_budget` returns `true`. Rustic exits silently with status
`0`, so your shell prints `Size check passed`.

Change `420` to `620` in `size.rs` and rerun just the last command. At
**620 kB**, `fits_budget` returns `false`. The assertion fails, Rustic reports
`Bundle too large` on standard error and exits with status `1`. You don’t
need to run Cargo again.

## Use the same rule in a Rust app

The CLI runs `main()`, which supplies the sample size. A Rust app can load
and check `size.rs` once, then call `fits_budget` directly for each bundle
it measures.

```mermaid
flowchart TD
    CLI["Command line"] --> Main["main() uses a sample"]
    App["Rust app"] --> Size["Measure each bundle"]
    Main --> Rule["fits_budget(size_kb)"]
    Size --> Rule
    Rule -->|true| Pass["Within budget"]
    Rule -->|false| Fail["Over budget"]
```

Your app chooses which functions the script can call and sets an execution
budget. The `no_std` core uses memory your app provides and has no Cargo
dependencies. See the [thermostat example](../examples/embed.rs).

## Performance

Rustic uses the AST interpreter by default. For repeated calls, you can
enable the [bytecode VM](automation.md#run-the-report)
and reuse a prepared program.

In the [temperature decision benchmark](../benchmarks/competitive/scripts/rust/decisions.rs),
the VM took **36.8–36.9 ns** per warm call and the interpreter took
**86.0–86.9 ns**. These [median times](../benchmarks/competitive/results/statistics.csv)
come from two runs on an Apple M5 with the script already loaded. The
benchmark measures in-process calls. It doesn’t compare CLI startup
times with Python or Node.js.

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
  slices are supported. See [error handling](../examples/errors.rs) for pattern matching,
  `Option`, `Result` and `?`. User-defined generics are unsupported.
- [Capacity limits](../src/lib.rs) include 65,536 tokens, 32,768 nodes, 1,024
  slots per frame and a maximum call depth of 64. The borrow pass has a bound
  of 512 live loans or locals in a scope. `--no-default-features` keeps the
  same capacities. `profile-host` remains available for compatibility.
