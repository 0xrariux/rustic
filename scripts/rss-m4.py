"""Measure per-process peak RSS on Darwin after building the release CLI."""
import argparse
import csv
from pathlib import Path
import re
import subprocess as sp
import sys

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("revision")
parser.add_argument("csv", type=Path)
parser.add_argument("--machine", required=True)
args = parser.parse_args()
if sys.platform != "darwin":
    parser.error("this script expects /usr/bin/time -l on macOS, with RSS in bytes")

def output(*args):
    return sp.check_output(args, text=True).strip()

rev = output("git", "rev-parse", args.revision)
sp.run(["git", "diff", "--exit-code", rev, "--", "src", "Cargo.toml", "Cargo.lock",
        ".cargo", "tests/data/hvac.rs"], check=True)
meta = dict(revision=rev, machine=args.machine, rustc=output("rustc", "-V"),
            cargo=output("cargo", "-V"))
engines = ("ast", "bytecode")
rows = []
for i in range(16):
    for engine in engines if i % 2 == 0 else engines[::-1]:
        p = sp.run(["/usr/bin/time", "-l", "target/release/rustic-script", "run",
                    "tests/data/hvac.rs", "hvac", "--engine", engine],
                   text=True, capture_output=True)
        if p.returncode or p.stdout.strip() != "tick returned [3, 0, 1], host calls 4":
            raise RuntimeError(p.stderr or p.stdout)
        rss = re.search(r"(\d+)\s+maximum resident set size", p.stderr)
        if not rss:
            raise RuntimeError(p.stderr)
        rows.append(dict(**meta, pair=i+1, engine=engine, rss_bytes=int(rss[1])))
with args.csv.open("w", newline="") as out:
    table = csv.DictWriter(out, fieldnames=rows[0], lineterminator="\n")
    table.writeheader()
    table.writerows(rows)
