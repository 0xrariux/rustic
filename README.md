<p align="center">
  <img src="assets/brand/rustic.png" width="112" height="112" alt="Rustic logo">
</p>
<h1 align="center">Rustic</h1>
<p align="center"><strong>Embeddable scripting for Rust</strong></p>

Keep a rule in a `.rs` file and change it without rebuilding your app.
Rustic checks and runs a small, statically typed subset of Rust. The
`no_std` core has no Cargo dependencies and uses memory you provide.

## Try it

Imagine a room at 12 °C. Your app knows whether anyone is home.
[This script](examples/rules/heating.rs) decides how many degrees to add.

```rust
fn tick(temp: i32) -> i32 {
    let target: i32 = 19;
    if occupied() && temp < target {
        target - temp
    } else {
        0
    }
}
```

With Rust 1.74 or newer, run the [example app](examples/embed.rs).

```sh
git clone --depth 1 --branch v0.1.0 https://github.com/0xrariux/rustic.git
cd rustic
cargo run --release --example embed
```

```text
occupied=true adjustment=7
occupied=false adjustment=0
```

Change `19` to `21` in `examples/rules/heating.rs` and run
`target/release/examples/embed` again. The first adjustment becomes `9`.
The same binary reads the new rule.

## Add it to your app

```toml
[dependencies]
rustic-script = { git = "https://github.com/0xrariux/rustic.git", tag = "v0.1.0" }
```

Your app supplies functions like `occupied()` and sets an execution budget.
Start with the default AST interpreter. For a rule you call often, enable
the `bytecode` feature and use the VM to prepare it once and reuse it.

**v0.1.0 is experimental.** The API, language subset and bytecode can change.

[Embedding and CLI](docs/using-rustic.md) · [Language guide](docs/language-m5.md) · [VM and memory](docs/bytecode.md) · [Examples](examples/)

## Benchmark

How much time does one step of a [heating and cooling controller](tests/data/hvac.rs) take?
Once warm, Rustic VM took **about 31% less time per tick than Lua**.
Starting fresh, Lua finished sooner at every tested count through 1,000 ticks.

| Engine | Preparation (µs) | First result (µs) | Warm tick (ns) |
| --- | ---: | ---: | ---: |
| Rust, compiled | N/A | 0.42 / 0.33 | 15.0 / 15.0 |
| Rustic AST | 307 / 307 | 312 / 311 | 402 / 402 |
| Rustic VM | 327 / 322 | 329 / 324 | 206 / 206 |
| Rhai AST | 121 / 124 | 329 / 337 | 1,212 / 1,226 |
| Rune | 310 / 310 | 2,143 / 2,179 | 556 / 566 |
| Mimas | 1,214 / 1,223 combined | 1,221 / 1,229 | 400 / 399 |
| Lua | 51 / 50 | 110 / 109 | 299 / 301 |

Medians from two runs on an Apple M5 (macOS ARM64, release builds), with
21 paired blocks each. The first result includes setup, preparation and
one call with the source in memory. Mimas measures setup and preparation
together. Warm ticks include host calls.

[Full results and limits (French)](docs/benchmark-concurrents-m5.md) · [Raw data](benchmarks/competitive/results/) · [Reproduce the benchmark](benchmarks/competitive/README.md)

## Credits and license

Rustic is a fork of [Subrust](https://github.com/orbitalhigh/subrust).
The core is available under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE).
See [NOTICE](NOTICE) for third-party credits and licenses.
