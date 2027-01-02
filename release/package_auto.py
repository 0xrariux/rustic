"""Build the offline source, reference host and comparison kit from HEAD."""
from pathlib import Path
import json
import os
import shutil
import subprocess as sp
import sys
import tomllib

sys.dont_write_bytecode = True

from verify_mac import (BASE, BUILD, LOCKS, NAMES, PROFILE, SOURCE, TARGET,
                        build, digest, dump, exercise, files, pack, record, require,
                        run, sums, unpack, validate, versions)

ROOT = Path(__file__).resolve().parents[1]
ALLOW = [".cargo/config.toml", "Cargo.toml", "Cargo.lock", "LICENSE-APACHE",
         "LICENSE-MIT", "NOTICE", "README.md", "assets/brand/rustic.png",
         "design/brand/fonts/OFL.txt", "automation", "examples", "src", "tests",
         "self/lex.rs", "self/parse.rs", "self/check.rs",
         "docs/automation.md", "docs/automation-bigint.md", "docs/automation-bounded.md",
         "docs/automation-capabilities.md", "docs/automation-cells.md", "docs/automation-core.md",
         "docs/automation-pipe.md", "docs/automation-reader.md", "docs/automation-replacement.md",
         "docs/automation-sessions.md",
         "scripts/check-automation.sh", "release/v0.2.0.md", "release/BINARY.md",
         "release/SECOND-MAC.md", "release/verify_mac.py", "release/package_auto.py",
         "release/check_relocation.py",
         "benchmarks/competitive/scripts/rust/decisions.rs",
         "benchmarks/competitive/results/statistics.csv", "devtools"]


def stage(src, rev):
    items = sp.check_output(["git", "ls-tree", "-r", "-z", rev, "--", *ALLOW], cwd=ROOT)
    for entry in items.split(b"\0")[:-1]:
        meta, name = entry.decode().split("\t", 1)
        mode, kind, oid = meta.split()
        require(kind == "blob" and mode in ("100644", "100755"), "unexpected link or mode")
        path = src / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(sp.check_output(["git", "cat-file", "blob", oid], cwd=ROOT))
    for item in ALLOW:
        require((src / item).exists(), "missing source item: " + item)
    (src / "REVISION").write_text(rev + "\n")
    for k, version in [("Cargo.toml", "0.1.1"), ("automation/Cargo.toml", "0.2.0"),
                       ("devtools/Cargo.toml", "0.2.1")]:
        require(tomllib.loads((src / k).read_text())["package"]["version"] == version, k)
    require(json.loads((src / "devtools/vscode/package.json").read_text())["version"] == "0.2.0", "VSIX")


def vendor(src):
    run("cargo", "vendor", "--frozen", "--offline", "--versioned-dirs",
        "--manifest-path", "automation/Cargo.toml", "--sync", "devtools/Cargo.toml", "vendor", cwd=src)
    notes = ["Third-party Cargo packages in the source kit, including optional and build dependencies.",
             "See licenses/ for the texts. See BUILD.json in the binary for the selected features.",
             "The winnow ndjson example with a local home directory was omitted.",
             "The seed bootstrap, fonts and benchmark dependencies are outside these packages.", ""]
    locked = {p["name"] + "-" + p["version"]: p["checksum"] for k in LOCKS
              for p in tomllib.loads((src / k).read_text())["package"] if "checksum" in p}
    require(sorted(locked) == sorted(p.name for p in (src / "vendor").iterdir()), "unexpected dependency set")
    for crate in sorted((src / "vendor").iterdir()):
        checks = crate / ".cargo-checksum.json"
        content = json.loads(checks.read_text())
        require(content["package"] == locked[crate.name], crate.name)
        if crate.name.startswith("winnow-"):
            rel = "examples/ndjson/example.ndjson"
            if (crate / rel).exists():
                require(content["files"].pop(rel) == digest(crate / rel), rel)
                (crate / rel).unlink()
        require({f: digest(crate / f) for f in files(crate) if f != checks.name} == content["files"], crate.name)
        checks.write_text(dump(content))
        info = tomllib.loads((crate / "Cargo.toml").read_text())["package"]
        notes.append(f"{crate.name}    {info['license']}")
        dest = src / "licenses" / crate.name
        dest.mkdir(parents=True)
        for f in crate.iterdir():
            if f.is_file() and f.name.upper().startswith(("LICENSE", "COPYING", "NOTICE", "UNLICENSE")):
                shutil.copyfile(f, dest / f.name)
        if not any(dest.iterdir()):
            # These four registry archives give SPDX terms and authors, but
            # link to the monorepo for the license text. Supply the MIT terms.
            require(info["name"] in ("objc2", "objc2-encode", "block2", "dispatch2")
                    and "MIT" in info["license"], crate.name)
            authors = ", ".join(a.split(" <")[0] for a in info["authors"])
            text = (src / "LICENSE-MIT").read_text().split("Permission is hereby granted", 1)[1]
            (dest / "MIT.txt").write_text(
                f"{crate.name}\n{info['repository']}\nCopyright (c) {authors} and contributors\n\n"
                "Permission is hereby granted" + text)
            notes.append("  MIT terms supplied separately from registry author and license metadata.")
    (src / "THIRD-PARTY.txt").write_text("\n".join(notes) + "\n")
    with (src / ".cargo/config.toml").open("a") as f:
        f.write('\n[source.crates-io]\nreplace-with = "local"\n[source.local]\ndirectory = "vendor"\n')


def check_paths(root):
    for name in files(root):
        data = (root / name).read_bytes()
        for path in ("Users", "home", "private/tmp", "var/folders", "private/var"):
            require(("/" + path + "/").encode() not in data, "embedded path in " + name)


def main():
    os.umask(0o077)
    require(len(sys.argv) == 2, "usage: python3 release/package_auto.py NEW_DIRECTORY")
    require(not run("git", "status", "--porcelain", cwd=ROOT), "use a clean checkout")
    rev = run("git", "rev-parse", "HEAD", cwd=ROOT)
    tools = versions()
    base = Path(sys.argv[1]).resolve()
    require(not base.is_relative_to(ROOT), "build outside the checkout")
    base.mkdir(parents=True)
    src, dest = base / SOURCE, base / "packages"
    dest.mkdir()
    stage(src, rev)
    vendor(src)
    check_paths(src)
    source = pack(src, dest)
    separate = base / "from archive"
    separate.mkdir()
    unpacked = unpack(source, separate, rev)
    binary, archive = build(unpacked, base / "build", tools)
    check_paths(binary)
    shutil.copyfile(archive, dest / NAMES[1])
    ref = unpack(dest / NAMES[1], separate, rev)
    exercise(ref, base / "empty")
    kit = base / "second-mac"
    kit.mkdir()
    for name in NAMES:
        shutil.copyfile(dest / name, kit / name)
    for old, new in [("REVISION", "REVISION"), ("release/SECOND-MAC.md", "README.md"),
                     ("release/verify_mac.py", "verify_mac.py")]:
        shutil.copyfile(src / old, kit / new)
    artifacts = {NAMES[0]: record(source, rev, "source+vendor", "source"),
                 NAMES[1]: record(archive, rev, PROFILE, TARGET)}
    manifest = dict(schema=1, revision=rev, candidate=BASE, artifacts=artifacts, tools=tools,
                    executable=digest(binary / "bin/rustic-auto"), command=BUILD,
                    locks={k: digest(src / k) for k in LOCKS})
    (kit / "manifest.json").write_text(dump(manifest))
    (kit / "SHA256SUMS").write_text(sums(kit, files(kit)))
    validate(kit)
    check_paths(kit)
    outer = pack(kit, dest, internal=False).rename(dest / (BASE + "-second-mac.tar.gz"))
    artifacts[outer.name] = record(outer, rev, "verification-kit", TARGET)
    (dest / "manifest.json").write_text(dump(manifest))
    (dest / "SHA256SUMS").write_text(sums(dest, files(dest)))
    print((dest / "SHA256SUMS").read_text(), end="")


if __name__ == "__main__":
    main()
