<p align="center">
  <img src="assets/brand/rustic.png" width="96" alt="">
</p>

# Rustic

Rustic is a statically typed scripting language based on a subset of Rust.
Run a `.rs` file from the command line in a project written in any language,
or call its functions from a Rust app. Edit a rule and run it again without
rebuilding your app.

You can use Rustic for small automation tasks you’d usually write in
Python (`.py`) or JavaScript (`.mjs`). Once you have the `rustic-script`
binary, you can run your scripts without Python, Node.js or a Rust toolchain.

## Try it

Your web app’s JavaScript bundle must stay at or below 500 kB. Let’s check
that rule with two sample sizes.

### Build the CLI once

You’ll need Git and Rust 1.74 or newer with Cargo. Start in the directory
where you keep your projects.

```sh
git clone https://github.com/0xrariux/rustic.git
cd rustic
cargo build --release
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
dependencies. See the [embedding guide](docs/using-rustic.md#embedding)
and the [thermostat example](examples/embed.rs).

## Performance

Rustic uses the AST interpreter by default. For repeated calls, you can
enable the [bytecode VM](docs/using-rustic.md#compare-both-engines-with-rust)
and reuse a prepared program.

In the [temperature decision benchmark](benchmarks/competitive/scripts/rust/decisions.rs),
the VM took **36.8–36.9 ns** per warm call and the interpreter took
**86.0–86.9 ns**. These [median times](benchmarks/competitive/results/statistics.csv)
come from two runs on an Apple M5 with the script already loaded. The
benchmark measures in-process calls. It doesn’t compare CLI startup
times with Python or Node.js.

## Language and examples

**v0.1.0 is experimental.** The embedding API and bytecode format may change.
Rustic supports structs, slices and pattern matching. You can’t define
your own generic types yet.

- [Check which Rust features work](docs/using-rustic.md#dialect-limits).
- [Handle missing values](examples/errors.rs) with `Option`, `Result` and `?`.
- [Call host functions](tests/data/hvac.rs) in a simulated heating and cooling system.

For more detail, the [language guide](docs/language-m5.md) and
[VM memory guide](docs/bytecode.md) are available in French.

To report a bug, include the smallest script that reproduces it, the
command you ran, what you expected and what happened.

## License

Rustic is a fork of [Subrust](https://github.com/orbitalhigh/subrust).
The core is available under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE).
See [NOTICE](NOTICE) for third-party credits.
