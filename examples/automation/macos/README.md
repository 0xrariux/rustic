# Package a local macOS app

This example uses a tiny Rust executable that prints its version as JSON when
called with `--release-info`. The script chooses the version checks, display name
and resource. Use an Apple Silicon Mac with Apple's command line tools. The
automation host needs Rust 1.85 or newer. Leave the ordinary host installed.

From the repository root, build a candidate and inspect the plan.

```sh
cargo build --manifest-path automation/Cargo.toml --release --locked --features macos-build,bytecode,bigint
host="$PWD/automation/target/release/rustic-auto"
cd examples/automation/macos/demo
"$host" preview package.rs
```

You should see a line beginning with `Preview only`. Preview runs the script
with its build authority removed. A script can describe its intended actions.
The description is advisory. Calls to external tools and file grants are denied.

## Build and check

Review the project before granting trust. Cargo builds can execute native
code from the project and dependencies, including build scripts. Use a private
checkout, trusted toolchain, populated Cargo cache and private output and
target directories without concurrent writers. Build scripts must be trusted
with the account's permissions. Host path checks apply to the script API.

```sh
mkdir -p target dist
tools="$(dirname "$(rustup which cargo)")"
"$host" build package.rs --trust-project --output dist --target "$PWD/target" \
    --tools "$tools" --read Cargo.toml --resource About.txt
/usr/bin/codesign --verify --deep --strict dist/Sample.app
/usr/bin/plutil -extract CFBundleDisplayName raw dist/Sample.app/Contents/Info.plist
```

Expect `Sample`. Change only the display name to `Sample Two` in `package.rs` and
repeat the build with `--assemble`. It reuses the release executable. Check the
display name again. Add `--engine bytecode` to opt into the VM. AST is the default.

## What the grant allows

- `run` and sessions retain the ordinary API. Only `build` with `--trust-project`
  accepts build capabilities. Supply a canonical absolute target and tool
  directory and a direct output directory beneath the project root.
- Each resource needs its own `--resource` grant. Relative names are checked
  component by component. Use `--read` for text inputs in the working directory.
- The host runs fixed commands with separate arguments and a filtered environment.
  Cargo uses locked, offline resolution. The host sets deployment and path remaps.
  Use `--timeout SECONDS` to set the overall deadline from 1 to 3600 seconds.
  The default is 1800 seconds. The script instruction budget is independent.
- Stage a single app, create typed properties, seal it with a local ad hoc
  signature and verify it before returning successfully. macOS exchanges the
  previous verified bundle atomically and reports its retained path. A tool
  failure or handled interruption discards the new stage. A forced kill can
  leave an unpublished temporary directory. No distribution or upload action
  is exposed.

The implementation follows [Rust's process API](https://doc.rust-lang.org/std/process/struct.Command.html),
[Unix process groups](https://doc.rust-lang.org/std/os/unix/process/trait.CommandExt.html#tymethod.process_group),
[Cargo build scripts](https://doc.rust-lang.org/cargo/reference/build-scripts.html)
and [Apple's bundle keys](https://developer.apple.com/library/archive/documentation/General/Reference/InfoPlistKeyReference/Articles/CoreFoundationKeys.html).
