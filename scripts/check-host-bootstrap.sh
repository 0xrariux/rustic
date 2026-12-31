#!/bin/sh
# Exercise the images on a host C build in a private tree. The upstream
# harnesses label sr0i as seed-built regardless of the actual compiler.
set -eu
cd "$(dirname "$0")/.."
cargo build --release
work=$(mktemp -d "$PWD/target/sr0i-host.XXXXXX")
mkdir -p "$work/target/release" "$work/tmp" "$work/bootstrap/sr0i"
cp -R bootstrap/sr1i "$work/bootstrap"
cp -R self tests "$work"
cp target/release/rustic-script "$work/target/release/"
cp bootstrap/sr0i/sr0i.c "$work/bootstrap/sr0i"
cd "$work"
export TMPDIR="$PWD/tmp"
cc -O2 -w -DHOSTCC -o bootstrap/sr0i/sr0i bootstrap/sr0i/sr0i.c
for script in verify verify-dialect verify-b4 verify-io verify-emit; do
    echo "HOSTCC (no seed) $script"
    sh "bootstrap/sr1i/$script.sh"
done
