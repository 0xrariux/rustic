# Inspect local data

An optional Unix host profile provides decimal arithmetic, table and pattern
operations, file checks and read-only Git observations. Ordinary scripts and
sessions keep their existing capabilities. The core stays dependency-free.

From the repository root, build the two tools with Rust 1.85 or newer.
The offline commands assume the locked dependencies are cached.

```sh
cargo build --manifest-path automation/Cargo.toml --release --offline --locked --features inspection,bytecode
cargo build --manifest-path devtools/Cargo.toml --release --offline --locked
host="$PWD/automation/target/release/rustic-auto"
dev="$PWD/devtools/target/release/rustic-dev"
cd examples/automation/inspection
RUSTIC_AUTO_BIN="$host" "$dev" doctor --profile inspection
"$dev" preview --profile inspection summary.rs
"$host" inspect price.rs
"$host" inspect price.rs --engine bytecode
"$host" inspect summary.rs --tree sample "$PWD" -- price.rs
```

Both price calls print `3.02`. Preview checks the buffer and lists referenced
operations, including calls inside branches. It runs no project code. Choosing
`inspection` in the editor enables static checks, completion, formatting and
preview. Run in the terminal with explicit grants. Use a matching candidate
for execution. The original 0.2.0 installation lacks this profile.

## Decimal rules

Pass finite decimal text. An optional sign, decimal point and base-ten exponent
are supported. The input limit is 112 bytes with at most 96 coefficient digits.
The stored exponent must fit −128 through 128. Use `dec_add`, `dec_sub`,
`dec_mul` or `dec_div` for 28 significant digits rounded to nearest, ties
to even, after each operation. `dec_cmp` compares exact values. `dec_round`
quantizes to 0 through 28 places with the same tie rule. `dec_ceil` rounds
toward positive infinity. Signed zero, exponents and significant trailing
zeroes can affect printed output. No binary floating-point conversions occur.

Division by zero, an out-of-range exponent or a quantized coefficient exceeding
28 digits fails the run. The profile uses the optional integer library for
bounded coefficients. Decimal limits are separate from configurable BigInt
budgets. The normal instruction, work, handle and storage limits still apply.

## Grants and limits

- `--read NAME` and `--write NAME` still grant individual working-directory leaves.
- `--tree LABEL ROOT` permits reading a whole operator-selected tree. Choose up
  to four canonical absolute directories containing only safe inputs. Use
  trusted trees with no concurrent writers. Hidden components, traversal,
  symlinks and some sensitive suffixes are rejected. This is not a sandbox
  for hostile repositories. A single file is limited to 8 MiB and combined
  reads to 128 MiB. Resource storage may impose an earlier limit.
- `--repo DIR` grants local Git status counts, HEAD and named local branches
  in one trusted checkout. Trust its Git configuration, attributes and filters.
  The host invokes `/usr/bin/git` with optional locks, lazy fetching, hooks
  and filesystem monitoring disabled. No remote command is exposed.
- Inspection has a 90-second deadline for external operations and an action
  budget of 2,048 units. Git costs 512 per command, with 32 MiB of stdout.
  Directory scans stop at 4,096 entries. Patterns have at most 512 bytes
  and 8,192 matches. Use small patterns and narrow input grants.

The optional `sha2` crate computes standard file digests. `regex` handles bounded
text and byte patterns without a shell. The existing process supervisor handles
Git cancellation and output bounds. See the [generated signatures](../../../devtools/inspection-api.md).
