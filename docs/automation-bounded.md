# Bounded collections and output

Build the optional host with `inspection`. Run the [station example](../examples/automation/bounded/main.rs) from the checkout root.

```sh
automation/target/release/rustic-auto --output-profile
automation/target/release/rustic-auto inspect examples/automation/bounded/main.rs --bounded-output
```

Look for `bounded-output-v1`. AST is the default. Add `--engine bytecode` to a host built with `bytecode`. This experimental grant belongs to one inspection. Source, ordinary input, stream and tree grants retain their previous rules. An ordinary invocation still has a 1 MiB output budget.

## Retained state

Allocate `table_new()` and `spool_new()` outside a reader block. Handles expire with the invocation, including on traps. A table has three independent ordered maps.

* `table_cell(t, row, column)` creates an empty mutable Text on first access. Appends survive reader advances. Copy what must survive from a block.
* `table_set(t, row, column, value)` and `table_get(t, row, column)` store unsigned integers. Unset cells read as zero.
* `table_index(t, key, value)` copies a UTF-8 key on first insertion and returns its first nonzero value. Pass zero for a lookup with zero on a miss.

Lookups take logarithmic time in the number of entries plus key comparison. Charge 160 bytes per text cell plus text length, 80 per numeric cell, 96 plus key length per index entry, up to 32 MiB combined. These accounting units bound the entry count and payload. Actual RSS also includes string capacity, tree nodes, allocator overhead, interpreter and stack. Text bytes count against the 64 MiB arena too. Up to 262,144 ordinary slots, 1 GiB of charged work in addition to the reader allowance, 131,072 inspection actions and 100 million execution steps bound this profile. A quota can stop the run before the input or output cap.

## Deferred output

Use `spool_push(s, "literal")`, `spool_append(s, text)` and `spool_copy(destination, source)` to append. Self-copy fails. `spool_equal(a, b)` compares all bytes. `spool_emit(s)` queues a snapshot alongside ordinary stdout. Publication uses 64 KiB chunks after successful evaluation. Traps and nonzero status discard queued stdout. A failing external sink may have received a prefix.

Each spool holds up to 16 MiB. All script spools share 48 MiB of chunk reservations, enough for a source, a rendering and a comparison. The separate output quota of 16 MiB covers stdout, stderr and file output together. This keeps small reports inexpensive and allows sixteen times the legacy volume without an unlimited stream. No allocation proportional to a complete spool is needed to emit it. Input Text values can still be large. `--bounded-stats` reports table charges, pinned cells, spool reservations, queued stdout bytes and retained arena charges on stderr at completion. These counters overlap and exclude process overhead.

For one explicit file grant, see [transactional replacement on macOS](automation-replacement.md).

For opt-in moves of owned Text, see [optional cells](automation-cells.md).
