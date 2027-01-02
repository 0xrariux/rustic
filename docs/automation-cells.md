# Moving Text between optional cells

Build the host with `inspection`. Check this particular executable before using the experimental grant. A version number or a positive reader, inspection or bounded output probe alone is insufficient.

```sh
cargo build --frozen --release --manifest-path automation/Cargo.toml --features inspection,bytecode
bin=automation/target/release/rustic-auto
test "$("$bin" --collections-profile)" = collections-v1 &&
  "$bin" inspect examples/automation/cells/main.rs --bounded-output --collections
```

AST is the default. Add `--engine bytecode` to select the VM. [The example](../examples/automation/cells/main.rs) stably orders three documents by priority, then emits each once. Equal keys retain input order. Swapping positions and taking ownership require no payload copy. Rendering to stdout still copies bytes.

```rust
fn main() {
    let queue = cells_new();
    let value = text("draft");
    cells_put(queue, 0, value);
    if cells_has(queue, 0) {
        let doc = cells_take(queue, 0);
        push(doc, "\n");
        stdout(doc);
    }
}
```

## Ownership and errors

* Create `Cells` before advancing a reader. Handles and storage belong to one invocation. A table alias addresses the same table.
* Positions range from 0 to 262143. Larger indices trap, even on a self swap. No bound depends on the number of items already inserted.
* `cells_has(c,i)` tests occupancy. `cells_view(c,i)` gives a read-only Text, empty on absence. An inserted empty string is occupied. Absence views remain empty. A view follows its value across swaps and expires at take.
* `cells_put(c,i,text)` requires a vacant position and a writable, independently owned Text. Block views, cell views and pinned sparse table cells are rejected. Moving an ordinary value, including an owned substring from a block, invalidates **all** its earlier handles. An occupied cell rejects insertion and retains its previous value. Take first to keep that value.
* `cells_take(c,i)` vacates the position and issues a fresh writable handle. A second take traps. Inside a reader block, this new handle expires on advance unless moved back first.
* `cells_swap(c,i,j)` also accepts vacant positions. A valid self swap is a no-op. No value is dropped.
* Invalid operations abort evaluation. Validation, reservation or quota failures leave owners and contents unchanged until invocation cleanup. No host operation recovers from process termination or an allocator abort. Transfer paths use fallible reservation before mutation. Failed attempts can consume work. A copied script handle cannot extend a lifetime. Alias invalidation is checked at run time.

## Accounting

The [bounded inspection limits](automation-bounded.md) apply. The 32 MiB table charge is shared by sparse tables and all Cells. Positions grow to the next power of two, charging eight bytes per reserved position including gaps. Each table adds a 96-byte empty descriptor and 128 arena bytes. Each successful put charges 96 plus the string capacity **cumulatively**, including after take. This bounds retained slots and repeated transfers. Data bytes already charged to the 64 MiB arena remain charged once. A take consumes a new ordinary slot. Old pinned IDs are retired until teardown. Ordinary slots are limited to 262144, pinned slots to 524287. Each host operation costs at least 128 units of work, plus eight per newly reserved position. Taken handles in a reader window follow the normal generation check.

The capacity counter is a conservative budget. RSS also includes spare vector capacity, slot descriptors, input copies, output buffers, runtime and allocator overhead. Instrumented builds verify the pointer, byte count and capacity across each transfer. Payloads can still be copied at import, slicing, key creation, rendering and publication.

## Tooling

`rustic-dev api --profile inspection --json` is a static catalog for the candidate. The cell entries declare `requiresHostProfile` and are unavailable on stable hosts. Use `rustic-dev doctor --profile inspection --json` with an explicit absolute `RUSTIC_AUTO_BIN`. Require `collections: true` separately from base profile compatibility. Static checks, completions and preview do not execute the script or establish deployment compatibility.
