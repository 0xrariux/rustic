#!/bin/sh
set -eu
# Local controls. The Linux seed must run separately on a clean AMD64 tree.
cd "$(dirname "$0")/.."
d="$PWD/target/m4/validation"
mkdir -p "$d"
run_check() {
    label=$1
    shift
    echo "$label $*"
    "$@" > "$d/$label.log" 2>&1 || { tail -45 "$d/$label.log"; exit 1; }
    awk '/test result:/ {p+=$4; f+=$6; i+=$8} END {if(p+f+i>0)print p,"passed",f,"failed",i,"ignored"}' "$d/$label.log"
}
git rev-parse HEAD
rustc -Vv
cargo -V
run_check check cargo check --lib
run_check check_vm cargo check --lib --features bytecode
run_check bare cargo check --lib --no-default-features
run_check bare_vm cargo check --lib --no-default-features --features bytecode
run_check debug cargo test --workspace
run_check release cargo test --workspace --release
run_check debug_vm cargo test --workspace --features bytecode
run_check release_vm cargo test --workspace --release --features bytecode
run_check nodef cargo test --workspace --no-default-features
run_check nodef_vm cargo test --workspace --no-default-features --features bytecode
run_check soak cargo test fuzz_soak -- --ignored
run_check soak_vm cargo test --features bytecode fuzz_soak -- --ignored
run_check tree cargo tree --edges normal,build,dev
run_check tree_vm cargo tree --edges normal,build,dev --features bytecode
run_check build cargo build --release
run_check build_vm cargo build --release --features bytecode
(
    if test -d "$PWD/target/toolchains/toolchains"; then
        export RUSTUP_HOME="$PWD/target/toolchains"
    fi
    export CARGO_TARGET_DIR=target/msrv
    rustc +1.74.0 -Vv
    run_check msrv cargo +1.74.0 test --workspace --no-default-features
    run_check msrv_vm cargo +1.74.0 test --workspace --no-default-features --features bytecode
)
for engine in ast bytecode; do
    target/release/rustic-script run examples/demo.rs none --engine "$engine"
    target/release/rustic-script run tests/data/hvac.rs hvac --engine "$engine"
    for case in tuples slices wide telemetry; do
        target/release/rustic-script run "tests/data/$case.rs" none --engine "$engine"
    done
done
target/release/rustic-script emit tests/seed/recurse.rs boot > "$d/recurse.img"
python3 - "$d/recurse.img" <<'PYTHON'
import hashlib
import pathlib
import sys
sha = hashlib.sha256(pathlib.Path(sys.argv[1]).read_bytes()).hexdigest()
print("recurse.img", sha)
if sha != '3a9a3a85e2374dad66995add4fcde442d44a2699cd3eb13f7827c2a5283f0c04':
    raise SystemExit("different seed image")
PYTHON
run_check fmt rustfmt --edition 2021 --check src/bytecode/mod.rs src/engine.rs scripts/profile-prep.rs tests/bytecode.rs tests/support/differential.rs tests/data/tuples.rs tests/data/slices.rs tests/data/wide.rs tests/data/telemetry.rs
run_check self sh self/regenerate.sh
git diff --exit-code -- self
run_check bootstrap sh scripts/check-host-bootstrap.sh
run_check clippy cargo clippy --all-targets --features bytecode
git diff --check
git diff main --check
git diff experiment/bytecode-m3 --check
echo ALL_OK
