"""Rebuild two committed trees, alternate both factors, or re-read the raw CSV."""
import argparse
import csv
import hashlib
import math
from pathlib import Path
import runpy
from statistics import median, quantiles
import subprocess as sp
import tempfile

M3 = "e2818d1a7179aa304dab7e16db86e498b40f8840"
bench = runpy.run_path("scripts/bench-bytecode.py")
OLD = tuple(bench["CASES"])
NEW = ("tuples", "slices", "wide", "telemetry")
bench["CASES"].update({name: ("none", 50000, 0) for name in NEW})
ENGINES = bench["ENGINES"]
ROUNDS = bench["ROUNDS"]
FILES = ("bytecode-m3-replay.csv", "bytecode-m4.csv", "bytecode-m4-extra.csv")


def output(*args):
    return sp.check_output(args, text=True).strip()


def build(path, rev):
    path.mkdir()
    sp.run(["tar", "-xf", "-", "-C", path], check=True,
           input=sp.check_output(["git", "archive", rev, "Cargo.toml", "Cargo.lock",
                                  "src", "tests/data", ".cargo"]))
    for case in OLD if rev == M3 else OLD + NEW:
        source = Path(f"tests/data/{case}.rs")
        if (path / source).read_bytes() != source.read_bytes():
            raise ValueError(f"{case} input has changed since {rev}")
    exe = path / "target/release/rustic-script"
    sizes = []
    for features in ([], ["--features", "bytecode"]):
        sp.run(["cargo", "build", "--release", "--locked", "--manifest-path",
                path / "Cargo.toml", "--target-dir", path / "target", *features], check=True)
        sizes.append(exe.stat().st_size)
    return exe, dict(revision=rev, default_bytes=sizes[0], feature_bytes=sizes[1])


def record(folder, machine, revision):
    revision = output("git", "rev-parse", revision)
    sp.run(["git", "merge-base", "--is-ancestor", M3, revision], check=True)
    if revision == M3:
        raise ValueError("specify an M4 revision")
    folder.mkdir(parents=True, exist_ok=True)
    Path("target").mkdir(exist_ok=True)
    common = dict(machine=machine, rustc=output("rustc", "-V"), cargo=output("cargo", "-V"),
                  warmup=100)
    with tempfile.TemporaryDirectory(dir="target") as tmp:
        runs = [build(Path(tmp) / str(i), rev) for i, rev in enumerate((M3, revision))]
        for extra, group in enumerate((OLD, NEW)):
            results = [[], []]
            for i in range(ROUNDS):
                for case in group:
                    source = Path(f"tests/data/{case}.rs").read_bytes()
                    digest = hashlib.sha256(source).hexdigest()
                    for engine in ENGINES if i % 2 == 0 else ENGINES[::-1]:
                        order = (0, 1) if i % 4 < 2 else (1, 0)
                        for j in (1,) if extra else order:
                            exe, info = runs[j]
                            sample = bench["sample"](exe, case, engine)
                            results[j].append(dict(pair=i + 1, **common, **info,
                                                   input_sha256=digest, **sample))
            for j in (1,) if extra else (0, 1):
                bench["write_rows"](folder / FILES[j+extra], results[j])


def read(path, group):
    with path.open(newline="") as src:
        data = list(csv.DictReader(src))
    if len(data) != len(group) * len(ENGINES) * ROUNDS:
        raise ValueError(f"wrong number of rows in {path}")
    for row in data:
        api, n, events = bench["CASES"][row["case"]]
        if (int(row["events"]) != events * (n + 101) or int(row["iterations"]) != n
                or int(row["warmup"]) != 100):
            raise ValueError(f"inconsistent workload in {path}")
        if row["engine"] == "bytecode" and "record_bytes" in row:
            used = int(row["instructions"]) * int(row["record_bytes"]) + sum(
                int(row[k]) for k in ("entry_bytes", "descriptor_bytes", "data_bytes"))
            if used != int(row["code_bytes"]) or used > int(row["reserved_bytes"]):
                raise ValueError(f"inconsistent memory accounting in {path}")
    rows = {}
    for case in group:
        for engine in ENGINES:
            subset = sorted([r for r in data if r["case"] == case and r["engine"] == engine],
                            key=lambda r: int(r["pair"]))
            if [int(r["pair"]) for r in subset] != list(range(1, ROUNDS + 1)):
                raise ValueError(f"missing or duplicate pairs for {case} {engine}")
            rows[case, engine] = subset
    return rows


def fmt(values):
    q1, mid, q3 = quantiles(values, n=4, method="inclusive")
    return f"{mid:.2f} [{q1:.2f}–{q3:.2f}]".replace(".", ",")


def difference(a, b):
    return [x-y for x, y in zip(a, b)]


def hot(rows):
    return [int(r["hot_ns"])/int(r["iterations"]) for r in rows]


def costs(rows):
    return [int(r["alloc_ns"])+int(r["generation_ns"]) for r in rows]


def report(folder):
    old, new, more = [read(folder / f, group) for f, group in zip(FILES, (OLD, OLD, NEW))]
    new.update(more)
    for case in OLD + NEW:
        a, b = [new[case, e] for e in ENGINES]
        ast, vm, prep = hot(a), hot(b), costs(b)
        print(case)
        for engine, rows in zip(ENGINES, [a, b]):
            print(engine, "load/first/hot", *(fmt([int(r[k]) for r in rows])
                  for k in ("load_ns", "first_ns")), fmt(hot(rows)))
        print("allocation/generation/C", *(fmt([int(r[k]) for r in b])
              for k in ("alloc_ns", "generation_ns")), fmt(prep))
        gain = median(ast)-median(vm)
        if gain > 0:
            print("AST/VM", round(median(ast)/median(vm), 3),
                  "paired AST-VM", fmt(difference(ast, vm)),
                  "break-even", math.ceil(median(prep)/gain))
        if case in OLD:
            base = old[case, "bytecode"]
            for x, y in zip(base, b):
                if x["revision"] != M3 or any(x[k] != y[k] for k in (
                        "machine", "rustc", "cargo", "input_sha256", "iterations", "events")):
                    raise ValueError(f"mismatched pair for {case}")
            for label, before, after in [("VM", hot(base), vm), ("C", costs(base), prep),
                                         ("AST", hot(old[case, "ast"]), ast)]:
                print(label, "M3", fmt(before), "M4-M3", fmt(difference(after, before)),
                      f"{100 * (median(after)/median(before)-1):+.2f}%")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--read", type=Path, help="directory with the three campaign CSVs")
    parser.add_argument("--out", type=Path, default=Path("target/m4-bench"))
    parser.add_argument("--revision", default="HEAD")
    parser.add_argument("--machine")
    args = parser.parse_args()
    if not args.read:
        if not args.machine:
            parser.error("--machine is required when measuring")
        record(args.out, args.machine, args.revision)
    report(args.read or args.out)
