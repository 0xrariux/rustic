# Inspection operations

Generated with `node devtools/build-api.js devtools/target/release/rustic-dev inspection`.

Use `rustic-dev preview --profile inspection FILE` for a static list of calls. See the [example and limits](../examples/automation/inspection/).

## `object_keys(Json) -> Rows`

Return object keys as rows.

- Access · `inspection · memory only`
- Errors · Resource budget exceeded, Expected an object

## `object_get(Json, Text) -> Json`

Read a key supplied as text.

- Access · `inspection · memory only`
- Errors · Resource budget exceeded, Expected an object and an existing key

## `object_has(Json, &str) -> bool`

Check for a literal key.

- Access · `inspection · memory only`
- Errors · Resource budget exceeded, Expected an object

## `dec_add(Text, Text) -> Text`

Calculate using 28 significant decimal digits and half-even rounding. Both arguments and the result are Text.

- Access · `inspection · memory only`
- Errors · Resource budget exceeded, Invalid decimal, exponent limit or division by zero

## `dec_sub(Text, Text) -> Text`

Calculate using 28 significant decimal digits and half-even rounding. Both arguments and the result are Text.

- Access · `inspection · memory only`
- Errors · Resource budget exceeded, Invalid decimal, exponent limit or division by zero

## `dec_mul(Text, Text) -> Text`

Calculate using 28 significant decimal digits and half-even rounding. Both arguments and the result are Text.

- Access · `inspection · memory only`
- Errors · Resource budget exceeded, Invalid decimal, exponent limit or division by zero

## `dec_div(Text, Text) -> Text`

Calculate using 28 significant decimal digits and half-even rounding. Both arguments and the result are Text.

- Access · `inspection · memory only`
- Errors · Resource budget exceeded, Invalid decimal, exponent limit or division by zero

## `dec_cmp(Text, Text) -> i64`

Compare finite decimal values exactly. Return -1, 0 or 1.

- Access · `inspection · memory only`
- Errors · Resource budget exceeded, Invalid decimal

## `dec_round(Text, usize) -> Text`

Quantize finite text to 0 through 28 places with half-even ties.

- Access · `inspection · memory only`
- Errors · Resource budget exceeded, Invalid scale, precision or decimal

## `dec_ceil(Text) -> Text`

Round finite text toward positive infinity to an integer value.

- Access · `inspection · memory only`
- Errors · Resource budget exceeded, Invalid decimal or coefficient limit

## `json_equal(Json, Json) -> bool`

Compare JSON structures recursively without converting numbers to floats.

- Access · `inspection · memory only`
- Errors · Resource budget exceeded, Invalid handle

## `tree_read(&str, Text) -> Text`

Read a UTF-8 file under a granted root.

- Access · `--tree LABEL ROOT`, `read access`
- Errors · Resource budget exceeded, Invalid path, link, encoding or byte limit

## `tree_list(&str, &str, &str) -> Rows`

List matching regular files in a granted directory by suffix, sorted by name.

- Access · `--tree LABEL ROOT`, `read access`
- Errors · Resource budget exceeded, Invalid path, link or directory limit

## `tree_file(&str, Text) -> bool`

Check a regular file. Missing paths fail the operation.

- Access · `--tree LABEL ROOT`, `read access`
- Errors · Resource budget exceeded, Missing path, denied tree or link

## `sha256_lines(&str, Text) -> Rows`

Return a row containing a SHA-256 digest and a line count.

- Access · `--tree LABEL ROOT`, `read access`
- Errors · Resource budget exceeded, Missing file, link or byte limit

## `byte_matches(&str, Text, &str) -> usize`

Count non-overlapping byte pattern matches in a file.

- Access · `--tree LABEL ROOT`, `read access`
- Errors · Resource budget exceeded, Pattern, match or file limit

## `captures(Text, &str) -> Rows`

Match a literal regex pattern against text. Column zero contains the whole match.

- Access · `inspection · memory only`
- Errors · Resource budget exceeded, Invalid pattern or capture limit

## `repo_head(&str) -> Text`

Resolve HEAD or a fully qualified local branch using Git.

- Access · `--repo DIR`, `Git read access`
- Errors · Resource budget exceeded, Invalid branch, timeout or Git failure

## `repo_changes(&str) -> Json`

Count porcelain status codes and lines starting with a literal prefix.

- Access · `--repo DIR`, `Git read access`
- Errors · Resource budget exceeded, Timeout, output limit or Git failure

## `replace_text(Text, &str, &str) -> Text`

Replace literal nonempty substrings.

- Access · `inspection · memory only`
- Errors · Resource budget exceeded, Invalid pattern or result size

## `separated(Text, &str) -> Rows`

Read tabular data including the header using a one-byte delimiter.

- Access · `inspection · memory only`
- Errors · Resource budget exceeded, Invalid table or delimiter

## `table_new() -> Table`

Allocate a sparse table before the first block.

- Access · `--bounded-output`
- Errors · Resource budget exceeded, Active block

## `table_cell(Table, usize, usize) -> Text`

Get or create persistent mutable Text at row and column.

- Access · `--bounded-output`
- Errors · Resource budget exceeded, Invalid table or storage limit

## `table_get(Table, usize, usize) -> usize`

Read a numeric cell, defaulting to zero.

- Access · `--bounded-output`
- Errors · Resource budget exceeded, Invalid table

## `table_set(Table, usize, usize, usize) -> ()`

Set a numeric cell in the separate integer plane.

- Access · `--bounded-output`
- Errors · Resource budget exceeded, Invalid table or storage limit

## `table_index(Table, Text, usize) -> usize`

Return the first number for an exact Text key. Zero requests lookup only.

- Access · `--bounded-output`
- Errors · Resource budget exceeded, Invalid table or storage limit

## `spool_new() -> Spool`

Allocate a staged UTF-8 output before reading.

- Access · `--bounded-output`
- Errors · Resource budget exceeded, Active block

## `spool_push(Spool, &str) -> ()`

Append a literal to the spool.

- Access · `--bounded-output`
- Errors · Resource budget exceeded, Spool limit

## `spool_append(Spool, Text) -> ()`

Append Text in chunks to the spool.

- Access · `--bounded-output`
- Errors · Resource budget exceeded, Spool limit

## `spool_copy(Spool, Spool) -> ()`

Append another spool in order.

- Access · `--bounded-output`
- Errors · Resource budget exceeded, Self-copy or spool limit

## `spool_equal(Spool, Spool) -> bool`

Compare two spools byte for byte.

- Access · `--bounded-output`
- Errors · Resource budget exceeded, Invalid spool

## `spool_emit(Spool) -> ()`

Queue the spool for stdout on success.

- Access · `--bounded-output`
- Errors · Resource budget exceeded, Output limit

## `writer_open(&str) -> Writer`

Lock the private working directory and stage one granted file on macOS.

- Access · `--bounded-output`, `--replace NAME or --create NAME`
- Errors · Resource budget exceeded, Grant, type, metadata, lock or I/O error

## `writer_spool(Writer, Spool) -> ()`

Write a spool to the exclusive temporary.

- Access · `--bounded-output`, `--replace NAME or --create NAME`
- Errors · Resource budget exceeded, Invalid writer, seal, budget or I/O error

## `writer_commit(Writer) -> ()`

Seal for publication on successful evaluation. Check for visible changes on sync errors.

- Access · `--bounded-output`, `--replace NAME or --create NAME`
- Errors · Resource budget exceeded, Invalid or sealed writer

## `cells_new() -> Cells`

Allocate optional Text cells before the first block. Requires collections-v1.

- Access · `--bounded-output`, `--collections`, `--collections-profile = collections-v1`
- Errors · Resource budget exceeded, Active block

## `cells_has(Cells, usize) -> bool`

Test occupancy, including an empty string.

- Access · `--bounded-output`, `--collections`, `--collections-profile = collections-v1`
- Errors · Resource budget exceeded, Invalid index

## `cells_view(Cells, usize) -> Text`

Borrow read-only Text, empty on absence. A take expires its aliases.

- Access · `--bounded-output`, `--collections`, `--collections-profile = collections-v1`
- Errors · Resource budget exceeded, Invalid index

## `cells_put(Cells, usize, Text) -> ()`

Move owned Text into an empty cell. All old aliases expire.

- Access · `--bounded-output`, `--collections`, `--collections-profile = collections-v1`
- Errors · Resource budget exceeded, Invalid index, occupied cell or borrowed Text

## `cells_take(Cells, usize) -> Text`

Vacate the cell and return a fresh writable owner.

- Access · `--bounded-output`, `--collections`, `--collections-profile = collections-v1`
- Errors · Resource budget exceeded, Invalid index or empty cell

## `cells_swap(Cells, usize, usize) -> ()`

Exchange positions without copying payloads. Equal indices are valid.

- Access · `--bounded-output`, `--collections`, `--collections-profile = collections-v1`
- Errors · Resource budget exceeded, Invalid index
