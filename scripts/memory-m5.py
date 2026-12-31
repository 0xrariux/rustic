"""Measure HVAC peak RSS and sample live memory in separate Darwin probes."""
import argparse
import csv
from pathlib import Path
import re
import runpy
import shutil
import subprocess as sp
import sys
import tempfile

protocol = runpy.run_path("scripts/bench-m5.py")
EXPECTED = "tick returned [3, 0, 1], host calls 4"
ARGS = ["run", "tests/data/hvac.rs", "hvac", "--engine"]
CHECKPOINT = """
#[cfg(feature = "bytecode")]
fn checkpoint(label: &str) {
    eprintln!("{label}");
    let mut line = String::new();
    std::io::stdin().read_line(&mut line).unwrap();
    if line.trim() == "exit" {
        std::process::exit(0);
    }
}
"""


def instrument(path, rev):
    exe, _ = protocol["build"](path, rev)
    original = path / "unmodified"
    shutil.copy2(exe, original)
    src = path / "src/engine.rs"
    text = src.read_text()
    # Pause after generating the program (before releasing the front end),
    # and after creating the VM (just before the first script invocation).
    for needle, label in [
        ("let generation = start.elapsed();", "compiled"),
        ("let mut vm = Runner::Bytecode(bc::Vm::new(&program, &mut stacks));", "ready"),
    ]:
        if text.count(needle) != 1:
            raise ValueError(f"{rev}: cannot locate {label}")
        text = text.replace(needle, needle + f'\n                checkpoint("{label}");')
    src.write_text(text + CHECKPOINT)
    sp.run(["cargo", "build", "--release", "--features", "bytecode", "--locked",
            "--manifest-path", path / "Cargo.toml", "--target-dir", path / "target"], check=True)
    return original, exe


def peak(exe, engine, stop=False):
    p = sp.run(["/usr/bin/time", "-l", exe, *ARGS, engine], capture_output=True,
               text=True, input="exit\n" if stop else "")
    match = re.search(r"(\d+)\s+maximum resident set size", p.stderr)
    if p.returncode or not match or p.stdout.strip() != ("" if stop else EXPECTED):
        raise RuntimeError(p.stderr or p.stdout)
    if stop and not p.stderr.startswith("compiled\n"):
        raise RuntimeError("expected a stop after generation")
    return int(match[1])


def resident(exe):
    values = {}
    with sp.Popen([exe, *ARGS, "bytecode"], stdin=sp.PIPE, stdout=sp.PIPE,
                  stderr=sp.PIPE, text=True) as p:
        try:
            for stage in ("compiled", "ready"):
                if p.stderr.readline().strip() != stage:
                    raise RuntimeError(f"missing checkpoint {stage}")
                # Darwin ps reports RSS in KiB. Only query our own paused child.
                rss = sp.check_output(["/bin/ps", "-p", str(p.pid), "-o", "rss="])
                values[stage + "_rss_bytes"] = int(rss) * 1024
                p.stdin.write("continue\n")
                p.stdin.flush()
            stdout, stderr = p.communicate(timeout=10)
            if p.returncode or stderr or stdout.strip() != EXPECTED:
                raise RuntimeError(stderr or stdout)
        finally:
            if p.poll() is None:
                p.kill()
    return values


def measure(csv_path, revision, machine):
    revs = protocol["revisions"](revision)
    if csv_path.exists():
        raise FileExistsError("choose a new path for the RSS measurements")
    meta = protocol["metadata"](machine)
    rows = []
    Path("target").mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir="target") as tmp:
        runs = [instrument(Path(tmp).resolve() / str(i), r) for i, r in enumerate(revs)]
        for i in range(protocol["ROUNDS"]):
            engines, indices = protocol["order"](i)
            for engine in engines:
                for j in indices:
                    exe, probe = runs[j]
                    row = dict(pair=i+1, **meta, revision=revs[j], engine=engine,
                               peak_bytes=peak(exe, engine))
                    if engine == "bytecode":
                        row.update(compile_peak_bytes=peak(probe, engine, True), **resident(probe))
                    rows.append(row)
    csv_path.parent.mkdir(parents=True, exist_ok=True)
    protocol["bench"]["write_rows"](csv_path, rows)


def report(path):
    with path.open(newline="") as src:
        rows = list(csv.DictReader(src))
    revisions = list(dict.fromkeys(r["revision"] for r in rows))
    if len(revisions) != 2 or revisions[0] != protocol["M4"]:
        raise ValueError("expected a paired M4/M5 file")
    for rev in revisions:
        for engine in protocol["ENGINES"]:
            group = [r for r in rows if r["engine"] == engine and r["revision"] == rev]
            if sorted(int(r["pair"]) for r in group) != list(range(1, protocol["ROUNDS"]+1)):
                raise ValueError("missing or duplicate readings")
            print(rev, engine)
            for k in ("peak_bytes", "compile_peak_bytes", "compiled_rss_bytes", "ready_rss_bytes"):
                if group[0].get(k):
                    print(k, protocol["fmt"]([int(r[k]) for r in group]))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--read", type=Path)
    parser.add_argument("--out", type=Path, default=Path("target/m5-bench/rss.csv"))
    parser.add_argument("--revision", default="HEAD")
    parser.add_argument("--machine")
    args = parser.parse_args()
    if not args.read:
        if not args.machine or sys.platform != "darwin":
            parser.error("measuring requires Darwin and --machine")
        measure(args.out, args.revision, args.machine)
    report(args.read or args.out)
