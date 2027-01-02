#!/bin/sh
# The source archive includes the locked dependencies. A checkout needs a warm Cargo cache.
set -eu
cd "$(dirname "$0")/.."
case "${1:-quick}" in quick|full) ;; *) echo "usage: $0 [quick|full]" >&2; exit 2 ;; esac
test "$#" -le 1
suite=${1:-quick}
export CARGO_NET_OFFLINE=true
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
host() { action=$1; shift; cargo "$action" --frozen --manifest-path automation/Cargo.toml "$@"; }
for doc in docs/automation.md docs/automation-core.md docs/automation-capabilities.md release/v0.2.0.md; do
    test -s "$doc" || { echo "Missing guide $doc" >&2; exit 1; }
done
cargo check --frozen --lib --no-default-features
host build --release --features bytecode,bigint
auto=${CARGO_TARGET_DIR:-"$PWD/automation/target"}/release/rustic-auto
case "$auto" in /*) ;; *) auto="$PWD/$auto" ;; esac
demo="$PWD/examples/automation"
"$auto" --version
"$auto" --help >"$work/help"
grep -q -- '--stream' "$work/help"
if grep -q -- '--replace' "$work/help"; then exit 1; fi
printf 'north,10\nsouth,19\n' >"$work/change"
printf '{"count":2,"total":29}\n' >"$work/result"
printf 'expected station,integer\n' >"$work/reason"
for engine in default ast bytecode; do
    set --
    if test "$engine" != default; then set -- --engine "$engine"; fi
    "$auto" run "$demo/report.rs" "$@" <"$demo/quick.csv" >"$work/out"
    cmp "$demo/expected.json" "$work/out"
    "$auto" run "$demo/report.rs" "$@" <"$work/change" >"$work/out"
    cmp "$work/result" "$work/out"
    if "$auto" run "$demo/report.rs" "$@" <"$demo/invalid.csv" >"$work/out" 2>"$work/error"; then
        exit 1
    else
        test "$?" -eq 2
    fi
    test ! -s "$work/out"
    cmp "$work/reason" "$work/error"
    "$auto" run "$demo/exact/increment.rs" "$@" <"$demo/exact/input.json" >"$work/out"
    cmp "$demo/exact/expected.json" "$work/out"
    (cd "$demo/stream"; "$auto" run count.rs "$@" --stream sample.txt) >"$work/out"
    printf '4\n' >"$work/lines"
    cmp "$work/lines" "$work/out"
done
host test --release --features bytecode,bigint --test cli
if test "$suite" = full; then
    cargo test --frozen --workspace
    cargo test --frozen --release --no-default-features --features bytecode -- --include-ignored
    host test
    host test --release --features bytecode,bigint -- --include-ignored
    host test --release --all-features
    host test --release --all-features --examples
    cargo test --frozen --release --manifest-path devtools/Cargo.toml
fi
printf 'Passed %s checks.\n' "$suite"
