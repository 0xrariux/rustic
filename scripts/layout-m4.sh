#!/bin/sh
# Inspect a private compiler type in an isolated test build. No change to release code.
set -eu
cd "$(dirname "$0")/.."
mkdir -p target
revision=$(git rev-parse "${1:-HEAD}")
echo "$revision"
rustc -Vv
tmp=$(mktemp -d "$PWD/target/layout.XXXXXX")
git archive "$revision" src | tar -xf - -C "$tmp"
cat >> "$tmp/src/bytecode/compile.rs" <<'RS'
#[test]
fn report_compiler_size() {
    extern crate std;
    std::println!("Compiler={} Program={} Instruction={} Vm={} Stacks={} Mem={} Chk={}",
        core::mem::size_of::<Compiler>(), core::mem::size_of::<Program>(),
        core::mem::size_of::<Instruction>(), core::mem::size_of::<Vm>(),
        core::mem::size_of::<Stacks>(), core::mem::size_of::<Mem>(),
        core::mem::size_of::<Chk>());
}
RS
rustc --edition=2021 --test -O --cfg 'feature="bytecode"' "$tmp/src/lib.rs" -o "$tmp/layout"
"$tmp/layout" report_compiler_size --nocapture
