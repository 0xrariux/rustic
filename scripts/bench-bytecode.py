"""Reproduce the release comparison or read a previously recorded CSV."""
import argparse
import csv
import json
import math
from pathlib import Path
import re
from statistics import median, quantiles
import subprocess

# Keep the three original workloads and counts stable across revisions.
CASES = {
    "compute": ("none", 20000, 0),
    "decisions": ("none", 200000, 0),
    "host": ("test", 300000, 9),
    "hvac": ("hvac", 100000, 4),
}
ENGINES = ("ast", "bytecode")
ROUNDS = 16


def build(*flags):
    out = subprocess.check_output(
        ["cargo", "build", "--release", "--message-format=json", *flags], text=True
    )
    for line in out.splitlines():
        artifact = json.loads(line)
        if artifact.get("executable") and artifact["target"]["name"] == "rustic-script":
            return Path(artifact["executable"])
    raise RuntimeError("cargo did not produce rustic-script")


def sample(exe, name, engine):
    api, count, events_per_call = CASES[name]
    out = subprocess.check_output(
        [exe, "bench", f"tests/data/{name}.rs", api, str(count), "--engine", engine], text=True
    )
    values = {k: int(v) for k, v in re.findall(r"(\w+)=(\d+)", out)}
    steps, events = re.search(r"steps/call: (\d+).*host calls total: (\d+)", out).groups()
    expected = (count + 101) * events_per_call
    if int(events) != expected or values["iterations"] != count:
        raise RuntimeError(out)
    return dict(case=name, engine=engine, steps=int(steps), events=int(events), **values)


def write_rows(path, rows):
    fields = dict.fromkeys(k for row in rows for k in row)
    with path.open("w", newline="") as out:
        writer = csv.DictWriter(out, fieldnames=fields, lineterminator="\n")
        writer.writeheader()
        writer.writerows(rows)


def record(path, reference, reference_csv):
    base = build().stat().st_size
    exe = build("--features", "bytecode")
    size = exe.stat().st_size
    print(f"release bytes: default={base} bytecode={size} delta={size - base}")
    runs = [(exe, [])]
    if reference:
        if exe.samefile(reference) or path.resolve() == reference_csv.resolve():
            raise ValueError("use distinct binaries and distinct CSV files")
        runs.append((reference, []))
    for i in range(ROUNDS):
        for name in CASES:
            # Alternate both the engine and the revision that runs first.
            for engine in ENGINES if i % 2 == 0 else reversed(ENGINES):
                for binary, rows in runs if i % 4 < 2 else reversed(runs):
                    if name == "hvac" and binary == reference:
                        continue  # the milestone 2 VM cannot run this script
                    rows.append(dict(pair=i + 1, **sample(binary, name, engine)))
    write_rows(path, runs[0][1])
    if reference:
        write_rows(reference_csv, runs[1][1])


def read_rows(path):
    with path.open(newline="") as source:
        rows = list(csv.DictReader(source))
    cases = {r["case"] for r in rows}
    if not set(CASES) - {"hvac"} <= cases <= set(CASES):
        raise ValueError(f"{path}: missing or unknown cases")
    for case in cases:
        for engine in ENGINES:
            subset = [r for r in rows if r["case"] == case and r["engine"] == engine]
            if sorted(int(r["pair"]) for r in subset) != list(range(1, ROUNDS + 1)):
                raise ValueError(f"{case} {engine}: invalid pairs")
            _, count, events = CASES[case]
            if any(int(r["iterations"]) != count or int(r["events"]) != events * (count + 101)
                   for r in subset):
                raise ValueError(f"{case} {engine}: inconsistent workload")
    return rows


def compare(rows, baseline):
    for case in CASES:
        for engine in ENGINES:
            def hot(data):
                return [int(r["hot_ns"]) / int(r["iterations"]) for r in data
                        if r["case"] == case and r["engine"] == engine]
            old, new = hot(baseline), hot(rows)
            if not old or not new:
                continue
            delta = 100 * (median(new) / median(old) - 1)
            lo, _, hi = quantiles(new, method="inclusive")
            old_lo, _, old_hi = quantiles(old, method="inclusive")
            signal = "slower" if lo > old_hi else "faster" if hi < old_lo else "overlap"
            print(f"{case} {engine} vs baseline (ns): {display(old)} -> {display(new)} "
                  f"{delta:+.2f}% {signal}")


def display(values):
    lo, mid, hi = quantiles(values, n=4, method="inclusive")
    return f"{mid:.2f} [{lo:.2f}, {hi:.2f}]"


def report(rows):
    for name in CASES:
        if not any(r["case"] == name for r in rows):
            continue
        hot, first = {}, {}
        for engine in ENGINES:
            subset = [r for r in rows if r["case"] == name and r["engine"] == engine]
            first[engine] = [int(r["first_ns"]) for r in subset]
            hot[engine] = [int(r["hot_ns"]) / int(r["iterations"]) for r in subset]
            load = [int(r["load_ns"]) for r in subset]
            print(name, engine, "load/first/hot (ns)", display(load),
                  display(first[engine]), display(hot[engine]))
            print({k: v for k, v in subset[0].items() if v and (
                k.endswith("_bytes") or k in ("instructions", "steps", "events"))})
        vm = [r for r in rows if r["case"] == name and r["engine"] == "bytecode"]
        alloc = [int(r["alloc_ns"]) for r in vm]
        generate = [int(r["generation_ns"]) for r in vm]
        upfront = [a + g for a, g in zip(alloc, generate)]
        print("alloc/generate/sum (ns)", display(alloc), display(generate), display(upfront))
        gain = median(hot["ast"]) - median(hot["bytecode"])
        q1_ast = quantiles(hot["ast"], method="inclusive")[0]
        q3_vm = quantiles(hot["bytecode"], method="inclusive")[2]
        if gain <= 0 or q1_ast <= q3_vm:
            print("No clear gain")
            continue
        extra = median(upfront) + median(first["bytecode"]) - median(first["ast"])
        print(f"gain={gain:.2f} ns, speedup={median(hot['ast']) / median(hot['bytecode']):.2f}")
        print(f"break-even={median(upfront) / gain:.3f} ({math.ceil(median(upfront) / gain)}), "
              f"preallocated={math.ceil(median(generate) / gain)}, "
              f"with first call={1 + math.ceil(max(0, extra) / gain)}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--read", type=Path, help="report from CSV without running cargo")
    parser.add_argument("--csv", type=Path, default=Path("target/bytecode.csv"))
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--baseline", type=Path, help="compare hot costs to a saved CSV")
    group.add_argument("--reference", type=Path, help="also run a milestone 2 feature binary")
    parser.add_argument("--reference-csv", type=Path, default=Path("target/reference.csv"))
    args = parser.parse_args()
    if args.reference and args.read:
        parser.error("--reference requires a new campaign")
    if not args.read:
        if args.baseline and args.csv.resolve() == args.baseline.resolve():
            parser.error("output would overwrite the baseline")
        record(args.csv, args.reference, args.reference_csv)
    data = read_rows(args.read or args.csv)
    report(data)
    if args.reference or args.baseline:
        compare(data, read_rows(args.baseline or args.reference_csv))
