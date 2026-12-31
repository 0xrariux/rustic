#!/bin/sh
# Regenerate all six dialect programs without requiring the Linux seed.
set -eu
export PYTHONDONTWRITEBYTECODE=1
cd "$(dirname "$0")/.."
for step in lex parse check; do
    python3 "self/generate_$step.py"
done
for step in b4 io emit; do
    sh "subrust-boot/sr1i/verify-$step.sh" --generate
done
