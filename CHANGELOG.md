# Changelog

## 0.1.0

First experimental release of Rustic, derived from Subrust.

- Embed the dependency-free `no_std` core in a Rust application and supply
  host functions, storage and an execution budget.
- Check and run a Rust subset with the default AST interpreter or build
  the optional bytecode VM for repeated calls. A prepared VM program can
  outlive its parser and checker buffers.
- Use positional enum variants, nested matches, built-in `Option` and
  `Result`, `?`, tuples, slices and 128-bit integers within the
  [documented limits](docs/language-m5.md).
- Try the [host example](examples/embed.rs), the [seven error cases](examples/errors.rs)
  and the simulated [HVAC controller](tests/data/hvac.rs).
- Compare first results, warm calls and memory in the
  [paired benchmark](docs/benchmark-concurrents-m5.md).

The public version starts at 0.1.0. Earlier development snapshots inherited a
0.1.1 package field. The [release notes](release/v0.1.0.md) describe scope
and compatibility.
