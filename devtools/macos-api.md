# macOS build operations

Generated with `node devtools/build-api.js devtools/target/release/rustic-dev`.

Select `macos-build` for static checking. Stable rustic-auto 0.2.0 lacks these operations.
See the [local build example](../examples/automation/macos/) for explicit tool and output grants.
A preview can use memory operations and produce text. It cannot run project tools or write files.
External actions also fail on cancellation, timeout, nonzero exit or output overflow.

## `object_keys(Json) -> Rows`

Return object keys as rows.

- Access · `preview or build · memory only`
- Errors · Resource budget exceeded, Expected an object

## `object_get(Json, Text) -> Json`

Read a key supplied as text.

- Access · `preview or build · memory only`
- Errors · Resource budget exceeded, Expected an object and an existing key

## `object_has(Json, &str) -> bool`

Check for a literal key.

- Access · `preview or build · memory only`
- Errors · Resource budget exceeded, Expected an object

## `build_preview() -> bool`

Test whether the host is presenting a plan only.

- Access · `preview or build · memory only`
- Errors · Resource budget exceeded

## `toml_object(Text) -> Json`

Decode TOML into a typed data tree.

- Access · `preview or build · memory only`
- Errors · Resource budget exceeded, Invalid TOML or unsupported value

## `cargo_sources() -> Rows`

Inspect locked offline Cargo metadata.

- Access · `--trust-project`, `--tools DIR`, `--target DIR`, `Cargo and trusted project code`
- Errors · Resource budget exceeded, Invalid lockfile, unavailable packages or Cargo failure

## `checkout_clean(&str, usize, Text) -> bool`

Check the resolved package checkout at the requested parent depth.

- Access · `--trust-project`, `Git read access`
- Errors · Resource budget exceeded, Missing package, bad path, revision or Git failure

## `git_revision() -> Text`

Read the project HEAD.

- Access · `--trust-project`, `Git read access`
- Errors · Resource budget exceeded, Git failure or malformed revision

## `cargo_tests(&str, Text, &str, &str) -> Text`

Run two named integration suites in the locked offline release profile. Return their stdout.

- Access · `--trust-project`, `--tools DIR`, `--target DIR`, `Cargo and trusted project code`
- Errors · Resource budget exceeded, Invalid names, assembly mode, test failure or output limit

## `cargo_binary(&str, Text, bool) -> Json`

Build a named binary for a deployment target (true selects debug) and read its release info. Assembly skips compilation.

- Access · `--trust-project`, `--tools DIR`, `--target DIR`, `Cargo and trusted project code`
- Errors · Resource budget exceeded, Invalid target, Cargo failure or invalid release info

## `bundle_begin(&str) -> ()`

Stage a new app on the output volume.

- Access · `--trust-project`, `--output DIR`
- Errors · Resource budget exceeded, Invalid name, missing executable or existing stage

## `plist_text(&str, Text) -> ()`

Set a string property in the staged Info.plist.

- Access · `--trust-project`, `--output DIR`
- Errors · Resource budget exceeded, Missing stage or duplicate key

## `plist_bool(&str, bool) -> ()`

Set a boolean property in the staged Info.plist.

- Access · `--trust-project`, `--output DIR`
- Errors · Resource budget exceeded, Missing stage or duplicate key

## `bundle_field(&str, Text) -> ()`

Extend the staged build metadata with a string.

- Access · `--trust-project`, `--output DIR`
- Errors · Resource budget exceeded, Missing stage or duplicate key

## `bundle_copy(&str, &str) -> ()`

Copy one granted file to a new resource name.

- Access · `--trust-project`, `--output DIR`, `--resource FILE`
- Errors · Resource budget exceeded, Ungranted path, link, collision or copy failure

## `bundle_icon(&str, &str) -> ()`

Create an icon from a granted image with sips and iconutil.

- Access · `--trust-project`, `--output DIR`, `--resource FILE`
- Errors · Resource budget exceeded, Invalid image, path, collision or tool failure

## `bundle_seal() -> ()`

Check typed bundle metadata and arm64, sign ad hoc and verify. Commit follows successful script completion.

- Access · `--trust-project`, `--output DIR`, `local ad hoc signing`
- Errors · Resource budget exceeded, Invalid bundle, tool failure or output collision
