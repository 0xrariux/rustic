# Sequential UTF-8 input

Check the host with `rustic-auto --reader-profile`. This interface reports
`stream-reader-v1`. The interpreter is the default. Request bytecode explicitly
on a host with that feature. Neither engine retries a failed script.

## Count the lines

From the repository root with the locked dependencies cached, run the
[example](../examples/automation/stream/count.rs) on four synthetic lines.

```sh
cargo build --manifest-path automation/Cargo.toml --release --frozen --features bytecode
auto="$PWD/automation/target/release/rustic-auto"
cd examples/automation/stream
"$auto" run count.rs --stream sample.txt
"$auto" run count.rs --stream sample.txt --engine bytecode
```

Both commands print `4`, including the empty line. Use `--stream NAME` with
`run` or `inspect`. Each grant names a regular file in the working directory.
The host checks the opened descriptor and rejects symlinks, path components
and duplicate grants. The 16 grants are shared with `--read` and `--write`.
Each name can have only one grant. Ordinary `read_file` keeps its own limit.

## One reader per invocation at a time

* `reader_open(name: &str, policy: &str) -> Reader` takes literal arguments.
  Choose `strict` to trap at the zero-based byte offset of the first invalid
  sequence, or `replace` for one U+FFFD per maximal invalid subpart, as in
  Python UTF-8 decoding with `errors="replace"`. A partial sequence waits
  for more bytes. Only EOF makes the final incomplete sequence invalid.
* `reader_next(r: Reader) -> usize` advances and returns one of the values
  below. It may read ahead. A read, decoding or quota error traps the call
  and discards buffered output and staged files.
* `reader_block(r: Reader) -> Text` borrows the current nonempty block.
  Repeated calls return the same read-only handle. Access before advancing,
  at EOF, after closing, or using an expired handle traps.
* `reader_close(r: Reader)` releases the descriptor and invalidates the handle.
  Early close skips the unread suffix. Read through EOF for full validation.
  Returning or trapping also drops the reader, including on fuel exhaustion.
  Each [session call](automation-sessions.md) has independent resources.

| Value | Current data |
| --- | --- |
| 0 | EOF, repeatable, no block |
| 1 | Up to 1,024 terminated lines, including any final part of a continued line |
| 2 | Part of one line with more data to come and no terminator |
| 3 | Final unterminated line or its last part |

A block ends on a scalar boundary and retains all delimiters. CRLF stays
together. Other boundaries follow `str.splitlines()` in Python, including
CR, LF, VT, FF, FS, GS, RS, NEL, LS and PS. A lone LF is one empty line.
An empty file has no lines. No BOM stripping or newline conversion occurs.
To match a token across long fragments, keep the necessary suffix or a
matching state. A line terminator following a continuation closes that line.

**Every resource created after an advance expires on the next advance or
close**, including derived text and rows. Create persistent accumulators
before the first advance. Appends to those accumulators remain charged.
Limit their size separately. A script that saves every line still grows.

## Bounds

The input allocation holds 65,536 bytes plus three carried bytes.
The decoder refills below 131,076 pending bytes after removing consumed
data. Each input byte can expand to at most three UTF-8 bytes. The reserved
pending capacity is therefore 131,076 + 3 × 65,539 = 327,693 bytes.
There is one live returned block of at most 131,072 bytes. Together these
three buffers allow 524,304 bytes of payload, excluding allocator metadata,
the file descriptor, handles, and script allocations. No line-sized scratch
buffer is required.

Per invocation the streams share 128 MiB of raw input including invalid
bytes, plus at most one over-limit probe byte, and 65,536 read attempts.
A successful block of n decoded bytes grants up to min(2 MiB, 64n + 8192)
units of host work until the next advance or close, capped at 512 MiB of
work across the call. The regular 32 MiB work budget covers the remainder.
The existing 8 MiB resource accounting, 32,768 slots, fuel and 1 MiB total
output limits also apply. A closed reader retains a charged handle slot.
Resource accounting measures logical sizes. Process RSS also includes
capacity slack, the engine and other host facilities. Fuel and byte budgets
do not establish an operating-system I/O deadline or a filesystem snapshot.
