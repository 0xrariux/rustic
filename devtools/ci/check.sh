#!/bin/sh
# Run from any directory. The two lockfiles belong to separate workspaces.
set -eu
cd "$(dirname "$0")/../.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export CARGO_TARGET_DIR="$work/target"
cargo build --manifest-path automation/Cargo.toml --release --locked
host=$CARGO_TARGET_DIR/release/rustic-auto
if "$host" run devtools/examples/exact.rs >"$work/out" 2>"$work/error"; then
    echo 'Minimal host unexpectedly accepted BigInt' >&2
    exit 1
fi
test ! -s "$work/out"
grep -q 'require --features bigint' "$work/error"
cargo build --manifest-path automation/Cargo.toml --release --locked --features bytecode,bigint
export RUSTIC_AUTO_BIN="$host"
cargo test --manifest-path automation/Cargo.toml --release --locked --features bytecode,bigint
cargo test --manifest-path devtools/Cargo.toml --release --locked
cargo build --manifest-path devtools/Cargo.toml --release --locked
dev=$CARGO_TARGET_DIR/release/rustic-dev
"$dev" doctor --profile full --json
if "$dev" check --profile minimal devtools/examples/exact.rs >"$work/out" 2>"$work/error"; then
    exit 1
else
    test "$?" -eq 3
fi
grep -q D1002 "$work/error"
for example in hello exact; do
    file=devtools/examples/$example.rs
    "$dev" fmt --check "$file"
    for engine in ast bytecode; do
        "$dev" check --engine "$engine" "$file"
        "$host" run "$file" --engine "$engine" >"$work/out"
        cmp "devtools/examples/$example.expected" "$work/out"
    done
done
cat > "$work/write.rs" <<'SCRIPT'
fn main() {
    write_file("witness", text("done"));
}
SCRIPT
(
    cd "$work"
    "$dev" check write.rs
    "$dev" fmt --check write.rs
    test ! -e witness
    "$host" run write.rs --write witness
    printf done | cmp - witness
)
printf '%s\n' 'Both engines and capability checks passed.'
