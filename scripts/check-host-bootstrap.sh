#!/bin/sh
# Exercise the images on a host C build in a private tree. The upstream
# harnesses label sr0i as seed-built regardless of the actual compiler.
set -eu
cd "$(dirname "$0")/.."
cargo build --release
work=$(mktemp -d "$PWD/target/sr0i-host.XXXXXX")
mkdir -p "$work/target/release" "$work/tmp" "$work/subrust-boot/sr0i"
cp -R subrust-boot/sr1i "$work/subrust-boot"
cp -R self tests "$work"
cp target/release/rustic-script "$work/target/release/"
cp subrust-boot/sr0i/sr0i.c "$work/subrust-boot/sr0i"
cd "$work"
export TMPDIR="$PWD/tmp"
cc -O2 -w -DHOSTCC -o subrust-boot/sr0i/sr0i subrust-boot/sr0i/sr0i.c
for script in verify verify-dialect verify-b4 verify-io verify-emit; do
    echo "HOSTCC (no seed) $script"
    sh "subrust-boot/sr1i/$script.sh"
done
