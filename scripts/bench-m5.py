"""Rebuild M4 as delivered and M5, then pair both engines and revisions."""
import argparse
import hashlib
import math
import os
from pathlib import Path
import runpy
from statistics import median
import subprocess as sp
import tempfile

M4 = "67d5d44d59670c8ddb63f18d6b8a077c93113e34"
protocol = runpy.run_path("scripts/bench-m4.py")
bench = protocol["bench"]
output, build = protocol["output"], protocol["build"]
read, fmt = protocol["read"], protocol["fmt"]
hot, costs, diff = protocol["hot"], protocol["costs"], protocol["difference"]
COMMON = protocol["OLD"] + protocol["NEW"]
EXTRA = {"success": ("20, 22", 0, 42), "absence": ("0", 1, 0), "error": ("7, 0", 2, 1)}
bench["CASES"].update({name: ("none", 50000, 0) for name in EXTRA})
ENGINES = bench["ENGINES"]
ROUNDS = bench["ROUNDS"]
FILES = ("bytecode-m4-replay.csv", "bytecode-m5.csv", "errors-m5.csv")


def drivers(source):
    """Preserve the five acceptance functions and change only main."""
    funcs, main = source.split("fn main()")
    if "report(" not in main:
        raise ValueError("unexpected example driver")
    for case, (values, tag, n) in EXTRA.items():
        size = len(values.split(","))
        yield case, (funcs + f"""fn main() {{
    let xs: [u64; {size}] = [{values}];
    let (tag, value) = report(&xs);
    assert!(tag == {tag} && value == {n});
}}
""").encode()


def metadata(machine):
    return dict(machine=machine, rustc=output("rustc", "-V"), cargo=output("cargo", "-V"))


def order(i):
    engines = ENGINES if i % 2 == 0 else ENGINES[::-1]
    revisions = (0, 1) if i % 4 < 2 else (1, 0)
    return engines, revisions


def revisions(revision):
    rev = output("git", "rev-parse", "--verify", revision + "^{commit}")
    sp.run(["git", "merge-base", "--is-ancestor", M4, rev], check=True)
    sp.run(["git", "diff", "--exit-code", rev, "--", "examples/errors.rs",
            "tests/data", "scripts/bench-m4.py", "scripts/bench-bytecode.py"], check=True)
    return M4, rev


def digest(data):
    return hashlib.sha256(data).hexdigest()


def record(folder, machine, revision):
    revs = revisions(revision)
    folder.mkdir(parents=True, exist_ok=True)
    dest = [folder / f for f in FILES]
    if any(p.exists() for p in dest):
        raise FileExistsError("choose a fresh output directory to keep the previous campaign")
    meta = metadata(machine)
    Path("target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir="target") as tmp:
        work = Path(tmp).resolve()
        runs = [build(work / str(i), r) for i, r in enumerate(revs)]
        # The original M4 sampler uses paths relative to its working directory.
        inputs = work / "1/tests/data"
        for name, data in drivers(Path("examples/errors.rs").read_text()):
            script = inputs / f"{name}.rs"
            script.write_bytes(data)
            sp.run(["rustc", "--edition=2021", "-C", "overflow-checks=yes",
                    script, "-o", work / name], check=True)
            sp.run([work / name], check=True)
            for engine in ENGINES:
                p = sp.run([runs[0][0], "run", script, "none", "--engine", engine],
                           capture_output=True, text=True)
                if p.returncode != 1 or "error[S" not in p.stderr or p.stdout:
                    raise RuntimeError(f"unexpected M4 behavior on {name}: {p}")
        original = Path.cwd()
        try:
            os.chdir(work / "1")
            for extra, group in enumerate((COMMON, EXTRA)):
                results = [[], []]
                hashes = {k: digest((inputs / f"{k}.rs").read_bytes()) for k in group}
                for i in range(ROUNDS):
                    engines, indices = order(i)
                    for case in group:
                        for engine in engines:
                            for j in (1,) if extra else indices:
                                exe, info = runs[j]
                                measurement = bench["sample"](exe, case, engine)
                                results[j].append(dict(pair=i+1, **meta, warmup=100, **info,
                                                       input_sha256=hashes[case], **measurement))
                for j in (1,) if extra else (0, 1):
                    bench["write_rows"](original / dest[j+extra], results[j])
        finally:
            os.chdir(original)


def report(folder):
    old, new, more = [read(folder / f, group)
                      for f, group in zip(FILES, (COMMON, COMMON, EXTRA))]
    new.update(more)
    source = dict(drivers(Path("examples/errors.rs").read_text()))
    meta = old["compute", "ast"][0]
    revision = new["compute", "ast"][0]["revision"]
    print("Release native", meta["machine"], meta["rustc"], meta["cargo"])
    for rows, sha in [(old, M4), (new, revision)]:
        row = rows["compute", "ast"][0]
        print(sha, "default/bytecode bytes", row["default_bytes"], row["feature_bytes"])
        for (case, engine), group in rows.items():
            data = source[case] if case in EXTRA else Path(f"tests/data/{case}.rs").read_bytes()
            for r in group:
                if r["revision"] != sha or r["input_sha256"] != digest(data) or any(
                        r[k] != meta[k] for k in ("machine", "rustc", "cargo")):
                    raise ValueError(f"{sha} {case} {engine}: invalid pairing or source")
                if engine == "bytecode" and (int(r["record_bytes"]) != 24 or
                        (rows is new and int(r["retained_bytes"]) != 0)):
                    raise ValueError("unexpected layout or retained compiler tables")
    for case in (*COMMON, *EXTRA):
        print("\n" + case)
        for engine in ENGINES:
            rows = new[case, engine]
            print(engine, "M5 load/first/hot (ns)", *(fmt([int(r[k]) for r in rows])
                  for k in ("load_ns", "first_ns")), fmt(hot(rows)))
            if case in COMMON:
                base = old[case, engine]
                before, after = hot(base), hot(rows)
                print(engine, "M4 load/first/hot (ns)", *(fmt([int(r[k]) for r in base])
                      for k in ("load_ns", "first_ns")), fmt(before))
                print(engine, "paired M5-M4", fmt(diff(after, before)),
                      f"{100 * (median(after)/median(before)-1):+.2f}%")
        vm = new[case, "bytecode"]
        elapsed = [int(r["detach_ns"]) for r in vm]
        total = [a + b for a, b in zip(costs(vm), elapsed)]
        if case in COMMON:
            base = costs(old[case, "bytecode"])
            print("C M4 / paired C M5-M4", fmt(base), fmt(diff(costs(vm), base)))
        print("M5 alloc / gen / C / detach / C+detach (ns)",
              *(fmt([int(r[k]) for r in vm]) for k in ("alloc_ns", "generation_ns")),
              fmt(costs(vm)), fmt(elapsed), fmt(total))
        a, b = median(hot(new[case, "ast"])), median(hot(vm))
        print("M5 AST/VM", round(a/b, 3), "C+detach / hot gain (calls)",
              math.ceil(median(total)/(a-b)) if a > b else "n/a")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--read", type=Path)
    parser.add_argument("--out", type=Path, default=Path("target/m5-bench"))
    parser.add_argument("--revision", default="HEAD")
    parser.add_argument("--machine")
    args = parser.parse_args()
    if not args.read:
        if not args.machine:
            parser.error("--machine is required when measuring")
        record(args.out, args.machine, args.revision)
    report(args.read or args.out)
