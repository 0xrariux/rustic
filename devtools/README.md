# Edit a Rustic automation script

Start with [the VS Code walkthrough](vscode/README.md) if you already have both
tools. The companion uses the same parser, type checker, diagnostics and host
function definitions as [rustic-auto](../docs/automation.md). The editor calls
the companion directly. There is no background language server.

## Build the tools

Use Rust 1.85 or newer on a Unix system. Each Cargo workspace has its own lockfile.
The core still supports Rust 1.74. From the repository root, build the companion
and, if needed, a full automation host.

```sh
cargo build --locked --release --manifest-path devtools/Cargo.toml
cargo build --locked --release --manifest-path automation/Cargo.toml --features bytecode,bigint
export RUSTIC_DEV_BIN="$PWD/devtools/target/release/rustic-dev"
export RUSTIC_AUTO_BIN="$PWD/automation/target/release/rustic-auto"
"$RUSTIC_DEV_BIN" doctor --json
```

Expect `compatible` to be true. Change just `RUSTIC_AUTO_BIN` to a missing
absolute path for one call. Doctor reports `unknown` and exits with status 3.
It runs tiny built-in probes without file grants in an isolated directory.
It never runs your project. A profile describes what to check statically.
Doctor independently tests the installed binary. Check the separate `reader`
flag before using streaming input with a host that reports 0.2.0. Earlier builds
can pass the basic profile checks without implementing `stream-reader-v1`.

For the desktop app, put both executables in `~/.local/bin` so they work
when you open VS Code from the Dock. Keep any existing compatible host.
Building the extension needs Node.js and zip. Running the extension uses
VS Code's own runtime. Running a script from the terminal needs only the host
and any utilities called by your chosen launcher.

```sh
sh devtools/vscode/build.sh
code --install-extension devtools/dist/rustic-dev.vsix
```

Use `code --uninstall-extension rustic-local.rustic-dev` to remove the extension.
Remove the companion separately if you installed it exclusively for the editor.

## Find a host function

```sh
rustic-dev api --json --profile full
```

Look for `big_parse`. Switch just the profile to `minimal` and its `available`
field becomes false. The ordinary profiles are `minimal`, `bigint`, `bytecode` and
`full`. Signatures come from the host registry. The catalogue adds descriptions,
failure cases and required grants. A grant is still checked by the host at run time.

## Check a macOS build script

The optional [macos-build catalogue](macos-api.md) extends the full profile.
Inspect it without granting access to any build tool. From the repository root,
use the sample script and the companion you just built.

```sh
script=examples/automation/macos/demo/package.rs
"$RUSTIC_DEV_BIN" check "$script" --profile macos-build
"$RUSTIC_DEV_BIN" api --profile macos-build --json
"$RUSTIC_DEV_BIN" doctor --profile macos-build --json
```

Doctor checks `RUSTIC_AUTO_BIN`. Expect status 3 and `macosBuild: false` on
the ordinary 0.2.0 host. Checking the same source with the default profile
reports D1006. A static check with the new profile can succeed on either
installation. Only an explicit invocation of a compatible host can start a build.

Follow the [sample](../examples/automation/macos/) to make a separate candidate.
Pass its absolute path as `RUSTIC_AUTO_BIN` for one Doctor invocation, or as
`RUSTIC_BUILD_HOST` to try the editor preview. Regenerate the API guide with
`node devtools/build-api.js "$RUSTIC_DEV_BIN" > devtools/macos-api.md`.

## Check unsaved text

```sh
printf '%s\n' 'fn main(){stdout(text("Hello"));}' | rustic-dev check --stdin --json demo.rs
```

Expect an empty `diagnostics` array. Replace `text("Hello")` with `"Hello"`
to see a type mismatch and a suggested fix. The logical filename need not exist.
Schema 1 uses zero-based lines and UTF-16 columns, with an exclusive end and
UTF-8 byte offsets. Use `--engine bytecode` to check VM compilation as well.
Neither checker creates a host session or opens script resources.

| Exit | Meaning |
| --- | --- |
| 0 | Success |
| 1 | Script error or a change needed by `fmt --check` |
| 2 | Invalid command |
| 3 | Missing feature or incompatible host |
| 4 | Tool, input or formatting failure |

## Format without running

```sh
rustic-dev fmt --check devtools/examples/hello.rs
```

This exits successfully. In a copy, change `main() {` to `main(){` and repeat
the check. The exit code becomes 1. Use `rustic-dev fmt FILE` to apply the change
or `rustic-dev fmt --stdin FILE` for a preview on stdout. Formatting requires
rustfmt. Set `RUSTIC_RUSTFMT` to its absolute path if needed.

The companion feeds a checked buffer to rustfmt with an isolated configuration.
It checks the output, compares tokens, comments and syntax tree node kinds, and
requires a stable second pass. A trailing comma may change if the parsed shape
stays the same. Mixed line endings and ambiguous rewrites are refused. This
conservative check can decline valid formatting changes. Script inputs are
limited to 1 MiB. Formatting and running are independent.

## Run both engines

```sh
rustic-auto run devtools/examples/hello.rs
rustic-auto run devtools/examples/hello.rs --engine bytecode
```

The first command prints `Hello` with AST. Changing the engine prints the
same line with the VM. An unavailable engine produces an error.

## Inspect inputs without executing a script

Use `rustic-dev preview --profile inspection FILE` for a static list of host
calls. This works on unsaved input with `--stdin`. The editor command
**Preview Build or Inspection** uses the same static check for an inspection
buffer. Launch these scripts from a terminal with explicit grants. See the
[profile guide](../examples/automation/inspection/) and
[generated operations](inspection-api.md). The optional companion probes
`--inspection-profile` in Doctor to distinguish a matching candidate from a
stable installation. The installed extension can remain unchanged.

## Repeat the checks

- `cargo test --locked --release --manifest-path devtools/Cargo.toml` runs the companion tests.
- `node --test devtools/vscode/test/unit.js` exercises a test double. A graphical session needs a separate desktop check.
- `sh devtools/ci/check.sh` exercises both engines with rustfmt on PATH.
- `sh scripts/check-automation.sh full` runs the offline core and host checks.

The extension uses VS Code's [language providers](https://code.visualstudio.com/api/language-extensions/programmatic-language-features),
[document positions](https://code.visualstudio.com/api/references/vscode-api#Position)
and [workspace trust](https://code.visualstudio.com/api/extension-guides/workspace-trust).
