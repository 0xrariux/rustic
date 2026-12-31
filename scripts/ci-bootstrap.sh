#!/bin/sh
# Use a fresh checkout. The seed produces executables inside the vendor tree.
set -eu
cd "$(dirname "$0")/.."
test "$(uname -sm)" = "Linux x86_64"
export LC_ALL=C
unset CARGO_TARGET_DIR
TMPDIR=$(mktemp -d)
export TMPDIR
echo "Bootstrap logs in $TMPDIR"
rustc -Vv
cargo -V
(
    cd subrust-boot/vendor/stage0-posix/bootstrap-seeds/POSIX/AMD64
    sha256sum -c - <<'SUMS'
66c95985e668f20f2465c2b876f83fef066fd7c8c2dd3adb51a969f2d7120c8b  hex0-seed
153b8915b73bd07132b59538d10fe53d26578eb160a67db72af07aaa61c51b3b  kaem-optional-seed
SUMS
)
# Prebuild the oracle so verify-sr0i also runs the two-level P1pp comparison.
cargo build --release --locked
if ! sh subrust-boot/bootstrap-all.sh; then
    tail -100 "$TMPDIR/bootstrap-all.log"
    exit 1
fi
grep -E 'PRIZE: seed->P1pp' "$TMPDIR/bootstrap-all.log"
grep -E 'three-way corpus:|byte-identical over|fasm.*OK|IEEE.*PASS' "$TMPDIR/bootstrap-all.log"
for script in verify verify-dialect verify-b4 verify-io verify-emit; do
    sh "subrust-boot/sr1i/$script.sh"
done
