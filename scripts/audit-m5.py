"""Audit all previous test names and Clippy diagnostics on committed snapshots."""
import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import subprocess as sp
import tempfile

MAIN = "ebac16b2e1a425deb83916c0d27b7c9dc3e68a1f"
M4 = "67d5d44d59670c8ddb63f18d6b8a077c93113e34"
CANDIDATE = "c72b54999be831d6f4a6cc4be3ee4fdf2662fe10"


def cargo(tree, *args):
    return sp.check_output(["cargo", *args], cwd=tree, text=True)


def warnings(tree, flags):
    # The lib and integration targets can produce duplicates. Collapse those
    # at a single location, then compare without line numbers so moved code
    # still matches. Keep separate occurrences on different lines.
    sites = defaultdict(set)
    data = cargo(tree, "clippy", "--locked", "--all-targets", *flags, "--message-format=json")
    for line in data.splitlines():
        obj = json.loads(line)
        if obj["reason"] != "compiler-message":
            continue
        msg = obj["message"]
        if msg["level"] != "warning":
            continue
        for span in msg["spans"]:
            if span["is_primary"]:
                key = (span["file_name"], (msg.get("code") or {}).get("code"), msg["message"],
                       span["text"][0]["text"].strip(), span["column_start"])
                sites[key].add(span["line_start"])
    return Counter({k: len(v) for k, v in sites.items()})


def audit(revision):
    rev = sp.check_output(["git", "rev-parse", "--verify", revision + "^{commit}"],
                          text=True).strip()
    for parent, child in ((MAIN, CANDIDATE), (M4, CANDIDATE), (CANDIDATE, rev)):
        sp.run(["git", "merge-base", "--is-ancestor", parent, child], check=True)
    Path("target").mkdir(exist_ok=True)
    previous = {}
    print(sp.check_output(["cargo", "clippy", "-V"], text=True).strip())
    for name, sha in (("main", MAIN), ("M4", M4), ("candidate", CANDIDATE), ("M5", rev)):
        print(name, sha, flush=True)
        with tempfile.TemporaryDirectory(dir="target") as tree:
            sp.run(["tar", "-xf", "-", "-C", tree], check=True,
                   input=sp.check_output(["git", "archive", sha]))
            for engine, flags in [("ast", []), ("bytecode", ["--features", "bytecode"])]:
                if engine == "bytecode" and name == "main":
                    continue
                diagnostics = warnings(tree, flags)
                listed = cargo(tree, "test", "--workspace", "--locked", *flags, "--", "--list")
                tests = Counter(line for line in listed.splitlines() if line.endswith(": test"))
                old_tests, old_warnings = previous.get(engine, (Counter(), Counter()))
                lost = old_tests - tests
                added = diagnostics - old_warnings
                print(engine, "listed (including ignored)", sum(tests.values()), "lost", sum(lost.values()),
                      "warnings", sum(diagnostics.values()), "new" if old_warnings else "baseline",
                      sum(added.values()), "cleared", sum((old_warnings-diagnostics).values()), flush=True)
                if lost or (old_warnings and added):
                    raise SystemExit(f"missing tests {lost}, new warnings {added}")
                previous[engine] = tests, diagnostics
    extra = previous["bytecode"][1] - previous["ast"][1]
    for warning in extra:
        print("VM-specific:", warning[0], warning[1], warning[3])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--revision", default="HEAD")
    audit(parser.parse_args().revision)
