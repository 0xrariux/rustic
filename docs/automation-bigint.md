# Exact integers in the automation host

Use `bigint` for counters or products that outgrow `u128`. The optional [automation package](../automation/Cargo.toml) uses `num-bigint`. The Rustic core and its fixed-width arithmetic are unchanged. Each `Big` value lives in the host for one invocation. A script holds an immutable typed handle.

## Increment a counter

Run these commands from the repository root on Unix with Rust 1.85 or newer. The first build needs the locked dependencies. AST is still the default.

```sh
cargo build --manifest-path automation/Cargo.toml --release --locked --features bytecode,bigint
auto="$PWD/automation/target/release/rustic-auto"
case_dir="$PWD/examples/automation/exact"
work=$(mktemp -d)
for engine in ast bytecode
do
  "$auto" run "$case_dir/increment.rs" --engine "$engine" < "$case_dir/input.json" > "$work/$engine.json"
  cmp "$case_dir/expected.json" "$work/$engine.json"
done
cat "$work/ast.json"
```

The input is the largest unsigned 128-bit integer. [The example](../examples/automation/exact/increment.rs) adds one and prints a JSON number.

```text
340282366920938463463374607431768211456
```

```rust
fn main() {
    let count = big_json(json_parse(stdin_text()));
    let next = big_add(count, big_from_u128(1u128));
    stdout(big_text(next));
    stdout(text("\n"));
}
```

The host reads the integer token directly. An earlier conversion to a JavaScript `Number` can already have discarded bits. Use an exact parser at both ends. If your protocol explicitly carries decimal strings, use `big_parse(json_string(value))` and `json_quote(big_text(n))`. For CSV, use `big_parse(field(rows, i, j))`. Handle currency scales and rounding explicitly in the script.

## Operations

| Call | Result |
| --- | --- |
| `big_parse(Text)` | A `Big` from ASCII decimal digits with optional leading `+` or `-`. Leading zeros are allowed. Whitespace, separators and fractions are rejected. |
| `big_json(Json)` | A `Big` from a JSON integer token. Strings, exponent notation and fractional tokens are rejected. |
| `big_text(Big)` | Canonical decimal `Text` without redundant zeros or a plus sign. All representations of zero yield `0`. |
| `big_from_i128(i128)`, `big_from_u128(u128)` | Exact conversion to `Big` within the configured limit. |
| `big_i128(Big)`, `big_u128(Big)` | Checked conversion. Negative unsigned inputs and out-of-range values fail. |
| `big_cmp(a,b)` | An `i64` of −1, 0 or 1 for two `Big` values. |
| `big_add(a,b)`, `big_sub(a,b)`, `big_mul(a,b)` | Exact signed sum, difference or product within the limit. |
| `big_div(a,b)`, `big_rem(a,b)` | Quotient truncated toward zero and remainder with the dividend's sign. Both reject zero divisors. |

For −7 and 3, division gives −2 and the remainder is −1. Python floor division would give −3 and 2. To obtain floor division when signs differ and the remainder is nonzero, subtract one from the quotient and add the divisor to the remainder.

## Bound a run

Place limits before `--`. Values are positive integers. Repeated settings and settings above the maximum are rejected.

| Option | Default | Maximum | Scope |
| --- | ---: | ---: | --- |
| `--big-input` | 1,024 | 4,096 | Digits in one decimal operand, including leading zeros and excluding the sign |
| `--big-digits` | 1,024 | 4,096 | Magnitude of every stored value, including intermediate results, in decimal digits |
| `--big-output` | 1,048,576 | 1,048,576 | Total bytes materialized by `big_text` including signs |
| `--big-count` | 2,048 | 32,768 | Number of live integers, retained until the run ends |
| `--big-work` | 8,388,608 | 33,554,432 | Integer work units, also charged to the general host budget |

A two-digit result budget rejects the increment of 99.

```sh
printf '99\n' | "$auto" run "$case_dir/increment.rs" --big-digits 2
```

The [ordinary limits](automation.md#permissions-and-limits) also apply. Accounting charges a fixed cost per operation, operand lengths in 32-bit words, a product of lengths for multiplication and division, and quadratic estimates for decimal conversion. The first integer reserves work for the decimal ceiling. Oversized inputs and obviously oversized products are rejected early. Results close to a limit are checked before being stored. The host charges 32 bytes plus 8 bytes per 64 bits of magnitude, rounded up, to its storage counter. This bounds accounted data. Allocator overhead, temporary arithmetic buffers, the parser, stacks and process RSS are separate. Use process-level limits when an absolute memory or wall-clock ceiling is required.

Each new invocation gets a new arena. Dropping the host releases the arena and any unpublished files. On error the CLI leaves stdout empty and reports the cause on stderr. A build without `bigint` rejects these calls during checking, before script I/O. There is no implicit fallback.

```sh
cargo test --manifest-path automation/Cargo.toml --locked --features bytecode,bigint
cargo build --manifest-path automation/Cargo.toml --release --locked --features bytecode
"$auto" run "$case_dir/increment.rs" < "$case_dir/input.json"
```

The final command intentionally fails with a missing feature diagnostic. The [ordinary CSV report](automation.md#run-the-report) still works in this build. No Python or Node installation is needed for either public example or for the package tests.
