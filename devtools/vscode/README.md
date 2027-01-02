# Rustic for VS Code

Open a local folder you trust. Save `demo.rs` there.

```rust
fn main() {
    stdout(text("Hello\n"));
}
```

Select **Rustic** in the language picker, then choose **Rustic: Run** in the
Command Palette. The Rustic output panel shows `Hello` and the engine. Change
only `text("Hello\n")` to `"Hello\n"`. Problems now reports that `stdout` expects
`Text`. Press Control+Space to explore host functions. Hover over one for its
signature, grants and possible failures. Type `Rustic greeting` for a snippet.

## Remember a script

Save `.rustic.json` at the root and reopen the document.

```json
{
  "scripts": {
    "demo.rs": { "profile": "full" }
  }
}
```

Ordinary Rust files keep their normal language mode. The extension searches
up to the workspace root. Open a folder to use a deeply nested project.
Each entry can name a relative `command` and an array of `args` to run from
that root. Review the launcher before trusting a project. Launchers must
honor `RUSTIC_BACKEND` and `RUSTIC_ENGINE`. Direct runs use rustic-auto with
no file grants unless you add arrays of filenames under `read`, `stream` (requires `stream-reader-v1`) or `write`.
The capacity launcher always receives `--check`.

**Rustic: Check** uses your current buffer. **Rustic: Format** needs rustfmt.
Use `"rustic.formatOnSave": true` to opt in. **Rustic: Run** asks to save
changes before starting. AST is the default. **Rustic: Run with Bytecode**
requests the VM. An explicit Python backend stays Python. The environment
overrides `.rustic-backend`. A launch failure stops the command.

**Rustic: Doctor** checks the selected profile against the installed host.
Choose `minimal`, `bigint`, `bytecode` or `full`. Static diagnostics and completion
use the declared profile. Put `rustic-auto` and `rustic-dev` in `~/.local/bin` or set
absolute `RUSTIC_AUTO_BIN` and `RUSTIC_DEV_BIN` paths before launching VS Code.
Restricted Mode only provides passive syntax highlighting. Use VS Code's
Extensions view to uninstall `rustic-local.rustic-dev`.

## Preview a local macOS build

Declare the file under `scripts` in `.rustic.json` with
`{"profile":"macos-build"}`. Point `RUSTIC_BUILD_HOST` at the absolute path
of a candidate built with `macos-build,bigint,bytecode`. Keep your ordinary
`RUSTIC_AUTO_BIN` for other scripts. Doctor checks that ordinary host.

Save the script and choose **Rustic: Preview Local Build**. This command runs
only the candidate's preview entry point. The script describes a plan without
file grants, Cargo or signing. Preview cannot confirm that a build will succeed.

**Rustic: Build Local App** asks for confirmation before running a reviewed
project launcher. For `scripts/local-build.rs`, the launcher must be a regular
file named `scripts/local-build` inside the project. Its only argument is
`build`. Configure any toolchain and target paths your launcher requires
in the editor environment. This command selects the Rustic backend for the
child process only. Cargo and the launcher can execute project code.
Review both before confirming. Ordinary Run commands reject this profile.

[Workspace Trust](https://code.visualstudio.com/api/extension-guides/workspace-trust)
is required for every command, including programmatic calls. Checking, hovering
and formatting use the companion and never invoke the project launcher.
