"""Offline Apple Silicon rebuild. Use only after authenticating the entire kit."""
import datetime as dt
import gzip
import hashlib
import io
import json
import os
from pathlib import Path, PurePosixPath
import platform
import re
import shutil
import subprocess as sp
import sys
import tarfile
import tempfile
import zlib

TARGET = "aarch64-apple-darwin"
PROFILE = "release/bytecode,bigint/strip=symbols/macos=11.0"
BASE = "rustic-auto-0.2.0-rc2"
SOURCE, BINARY = BASE + "-source", BASE + "-" + TARGET
NAMES = (SOURCE + ".tar.gz", BINARY + ".tar.gz")
HERE = Path(__file__).resolve().parent
LOCKS = ("Cargo.lock", "automation/Cargo.lock", "devtools/Cargo.lock")
BUILD = ["cargo", "build", "--frozen", "--release", "--target", TARGET,
         "--manifest-path", "automation/Cargo.toml", "--features", "bytecode,bigint",
         "--bin", "rustic-auto"]


def require(ok, message):
    if not ok:
        raise ValueError(message)


def sha(data):
    return hashlib.sha256(data).hexdigest()


def digest(file):
    return sha(file.read_bytes())


def dump(obj):
    return json.dumps(obj, indent=2, sort_keys=True) + "\n"


def run(*cmd, **kw):
    return sp.check_output(cmd, text=True, **kw).strip()


def versions():
    rust = run("rustc", "-Vv")
    require("host: " + TARGET in rust and platform.machine() == "arm64", "native Apple Silicon required")
    return dict(rustc=rust, cargo=run("cargo", "-V"), sdk=run("xcrun", "--show-sdk-version"),
                linker=run("xcrun", "ld", "-version_details"), clang=run("xcrun", "clang", "--version").splitlines()[0],
                python=platform.python_version(), zlib=zlib.ZLIB_RUNTIME_VERSION, os=platform.mac_ver()[0])


def files(root):
    for p in sorted(root.rglob("*"), key=lambda f: f.relative_to(root).as_posix()):
        require(not p.is_symlink() and (p.is_dir() or p.is_file()), "irregular input")
        if p.is_file():
            yield str(p.relative_to(root))


def sums(root, items):
    return "".join(f"{digest(root / k)}  {k}\n" for k in sorted(items))


def mode(name):
    return 0o755 if name in ("bin/rustic-auto", "scripts/check-automation.sh",
                             "devtools/ci/check.sh", "devtools/vscode/build.sh") else 0o644


def pack(root, dest, internal=True):
    if internal:
        require(not (root / "SHA256SUMS").exists(), "stage must be new")
        (root / "SHA256SUMS").write_text(sums(root, files(root)))
    out = dest / (root.name + ".tar.gz")
    with out.open("xb") as file, gzip.GzipFile(filename="", mode="wb", fileobj=file,
                                               mtime=0, compresslevel=9) as gz:
        with tarfile.open(fileobj=gz, mode="w", format=tarfile.PAX_FORMAT) as tar:
            for name in files(root):
                data = (root / name).read_bytes()
                info = tarfile.TarInfo(root.name + "/" + name)
                info.mode, info.size = mode(name), len(data)
                tar.addfile(info, io.BytesIO(data))
    return out


def unpack(archive, dest, revision):
    root = dest / archive.name.removesuffix(".tar.gz")
    # Inspect the complete namespace before creating anything. No extractall,
    # links, devices, duplicate names or inherited ownership.
    with tarfile.open(archive, "r:gz") as tar:
        seen, entries, total = set(), [], 0
        for item in tar:
            name = PurePosixPath(item.name)
            total += item.size
            require(item.isfile() and item.type == tarfile.REGTYPE and 0 <= item.size
                    and total <= 512 * 1024**2 and len(entries) < 30000
                    and len(name.parts) > 1 and name.parts[0] == root.name
                    and item.name == str(name) and ".." not in name.parts and "\\" not in item.name
                    and item.name.isprintable() and item.name.casefold() not in seen
                    and not item.linkname and not (set(item.pax_headers) - {"path"})
                    and (item.uid, item.gid, item.mtime, item.uname, item.gname) == (0, 0, 0, "", "")
                    and mode(str(name.relative_to(root.name))) == item.mode,
                    "unsafe or unexpected archive member")
            seen.add(item.name.casefold())
            entries.append(item)
        names = [e.name for e in entries]
        require(names == sorted(names), "noncanonical order")
        root.mkdir()
        for item in entries:
            path = dest / item.name
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("xb") as out:
                shutil.copyfileobj(tar.extractfile(item), out)
            path.chmod(item.mode)
    require((root / "REVISION").read_text() == revision + "\n", "wrong embedded revision")
    require((root / "SHA256SUMS").read_text() == sums(root, (k for k in files(root) if k != "SHA256SUMS")),
            "invalid content digest")
    return root


def build(src, work, tools):
    work.mkdir()
    for folder in ("home", "cargo", "tmp"):
        (work / folder).mkdir()
    wrapper = work / "compiler"
    # Cargo 1.85 derives crate disambiguators for local path dependencies from
    # their absolute location. This isolated graph has exactly one version of
    # each local package. Use distinct deterministic labels only for these.
    wrapper.write_text("""#!/bin/sh
exec "$PYTHON" -ISB "$WRAP" "$@"
""")
    helper = work / "flags.py"
    helper.write_text("""import os, sys
args = sys.argv[1:]
package = os.environ.get("CARGO_PKG_NAME")
if package in ("rustic-script", "rustic-auto") and "--crate-name" in args:
    kind = args[args.index("--crate-type")+1] if "--crate-type" in args else "probe"
    label = package + "-" + os.environ["CARGO_PKG_VERSION"] + "-" + kind + "-rc2"
    for i, arg in enumerate(args):
        if arg.startswith("metadata=") and args[i-1] == "-C":
            args[i] = "metadata=" + label

for var, path in [("SOURCE","/rustic"),("BUILD_ROOT","/build"),("SYSROOT","/rust")]:
    args.append("--remap-path-prefix=" + os.environ[var] + "=" + path)
if package == "rustic-auto" and "--crate-type" in args and args[args.index("--crate-type")+1] == "bin":
    # The linker uses the executable basename for its embedded identifier.
    import pathlib, subprocess
    folder = pathlib.Path(args[args.index("--out-dir")+1])
    i = next(i for i, a in enumerate(args) if a.startswith("extra-filename="))
    suffix = args[i].split("=", 1)[1]
    args[i] = "extra-filename=-rc2"
    # Keep the sysroot path out of the Apple linker's debug map and UUID.
    # Pass the path as one argument even when it contains commas or spaces.
    args += ["-C", "link-arg=-Xlinker", "-C", "link-arg=-oso_prefix",
             "-C", "link-arg=-Xlinker", "-C", "link-arg=" + os.environ["SYSROOT"] + "/"]
    result = subprocess.call(args, close_fds=False)
    if not result:
        for ext in ("", ".d"):
            (folder / ("rustic_auto-rc2"+ext)).rename(folder / ("rustic_auto"+suffix+ext))
    sys.exit(result)
os.execvp(args[0], args)
""")
    wrapper.chmod(0o700)
    sysroot = Path(run("rustc", "--print", "sysroot"))
    # Select real installed tool directories before clearing HOME (rustup shims).
    path = str(sysroot / "bin") + ":" + os.environ["PATH"]
    env = dict(PATH=path, LC_ALL="C", TZ="UTC", HOME=str(work / "home"),
               TMPDIR=str(work / "tmp"), CARGO_HOME=str(work / "cargo"),
               CARGO_TARGET_DIR=str(work / "target"), CARGO_NET_OFFLINE="true",
               CARGO_PROFILE_RELEASE_STRIP="symbols", CARGO_INCREMENTAL="0",
               MACOSX_DEPLOYMENT_TARGET="11.0", SOURCE_DATE_EPOCH="0",
               SOURCE=str(src), BUILD_ROOT=str(work), SYSROOT=str(sysroot),
               RUSTC_WRAPPER=str(wrapper), PYTHON=sys.executable, WRAP=str(helper))
    require(run("cargo", "-V", env=env) == tools["cargo"], "use matching Cargo from the Rust sysroot")
    run(*BUILD, cwd=src, env=env)
    binary = work / BINARY
    (binary / "bin").mkdir(parents=True)
    exe = binary / "bin/rustic-auto"
    shutil.copy(work / "target" / TARGET / "release/rustic-auto", exe)
    # Discard local object paths before the final ad hoc signature and all hashes.
    run("/usr/bin/strip", "-S", "-x", exe, env=env)
    run("/usr/bin/codesign", "--force", "--sign", "-", "--identifier", "rustic-auto", "--timestamp=none", exe, env=env)
    run("/usr/bin/codesign", "--verify", "--strict", exe, env=env)
    data = exe.read_bytes()
    for p in (src, work, sysroot, Path.home()):
        require(os.fsencode(p) not in data, "embedded local path")
    for item in ("REVISION", "LICENSE-APACHE", "LICENSE-MIT", "NOTICE", "THIRD-PARTY.txt"):
        shutil.copyfile(src / item, binary / item)
    shutil.copyfile(src / "release/BINARY.md", binary / "README.md")
    for key in ("report.rs", "quick.csv", "readings.csv", "expected.json", "invalid.csv", "exact", "stream"):
        rel = Path("examples/automation") / key
        (binary / rel).parent.mkdir(parents=True, exist_ok=True)
        if (src / rel).is_dir():
            shutil.copytree(src / rel, binary / rel)
        else:
            shutil.copyfile(src / rel, binary / rel)
    shutil.copytree(src / "licenses", binary / "licenses")
    rust = sysroot / "share/doc/rust"
    for name in ("COPYRIGHT", "LICENSE-APACHE", "LICENSE-MIT", "COPYRIGHT-library.html"):
        if (rust / name).is_file():
            shutil.copyfile(rust / name, binary / "licenses" / ("Rust-" + name))
    if (rust / "licenses").is_dir():
        shutil.copytree(rust / "licenses", binary / "licenses/Rust")
    require(any((binary / "licenses").glob("Rust-COPYRIGHT*")), "install Rust copyright notices")
    (binary / "BUILD.json").write_text(dump(dict(profile=PROFILE, command=BUILD,
        target=TARGET, locks={k: digest(src / k) for k in LOCKS},
        tools={k: v for k, v in tools.items() if k not in ("os", "python", "zlib")})))
    return binary, pack(binary, work)


def exercise(root, home):
    home.mkdir()
    host = root / "bin/rustic-auto"
    demo = root / "examples/automation"
    env = dict(HOME=str(home), PATH=str(home), TMPDIR=str(home))
    require(run(host, "--version", env=env) == "rustic-auto 0.2.0", "version")
    require(run(host, "--reader-profile", env=env) == "stream-reader-v1", "reader")
    for probe in ["inspection", "collections", "output", "build"]:
        require(sp.run([host, "--" + probe + "-profile"], env=env, capture_output=True).returncode == 2,
                "unexpected privilege profile")
    for engine in ([], ["--engine", "ast"], ["--engine", "bytecode"]):
        def check(script, data, expected, code=0, error=b""):
            r = sp.run([host, "run", demo / script, *engine], env=env, cwd=home, input=data,
                       timeout=20, capture_output=True)
            require((r.returncode, r.stdout, r.stderr) == (code, expected, error), "example " + script)
        quick = (demo / "quick.csv").read_bytes()
        check("report.rs", quick, b'{"count":2,"total":27}\n')
        check("report.rs", quick.replace(b"17", b"19"), b'{"count":2,"total":29}\n')
        check("report.rs", (demo / "invalid.csv").read_bytes(), b"", 2, b"expected station,integer\n")
        check("exact/increment.rs", (demo / "exact/input.json").read_bytes(),
              (demo / "exact/expected.json").read_bytes())


def difference(label, left, right):
    a, b = left.read_bytes(), right.read_bytes()
    if a != b:
        n = next((i for i, (x, y) in enumerate(zip(a, b)) if x != y), min(len(a), len(b)))
        return dict(file=label, offset=n, reference=a[n:n+8].hex(), observed=b[n:n+8].hex())


def record(path, rev, profile, target):
    return dict(revision=rev, profile=profile, target=target, size=path.stat().st_size, sha256=digest(path))


def validate(folder):
    rev = (folder / "REVISION").read_text().strip()
    require(re.fullmatch("[0-9a-f]{40}", rev), "invalid reference")
    names = [*NAMES, "manifest.json", "REVISION", "README.md", "verify_mac.py"]
    require(all((folder / k).is_file() and not (folder / k).is_symlink() for k in names), "kit inputs")
    require((folder / "SHA256SUMS").read_text() == sums(folder, names), "kit checksum mismatch")
    m = json.loads((folder / "manifest.json").read_text())
    require(m["schema"] == 1 and m["revision"] == rev and m["candidate"] == BASE, "wrong revision")
    expected = {NAMES[0]: record(folder / NAMES[0], rev, "source+vendor", "source"),
                NAMES[1]: record(folder / NAMES[1], rev, PROFILE, TARGET)}
    require(m["artifacts"] == expected, "mismatched artifacts or profile")
    return m


def compare(report, m):
    require(report["schema"] == 1 and report["revision"] == m["revision"]
            and report["candidate"] == BASE and report["manifest"] == sha(dump(m).encode())
            and report["target"] == TARGET and report["profile"] == PROFILE, "stale or foreign report")
    now = dt.datetime.now(dt.timezone.utc)
    when = dt.datetime.fromisoformat(report["utc"])
    require(-300 <= (now - when).total_seconds() <= 30 * 86400, "expired report")
    require(report["inputs"] == m["artifacts"] and report["reference"] == m["executable"]
            and report["functional"] is True, "failed or unverified inputs")
    tools = report["tools"]
    require(set(tools) == set(m["tools"]) and all(isinstance(v, str) and v for v in tools.values())
            and "host: " + TARGET in tools["rustc"], "inconsistent toolchain")
    require(all(re.fullmatch("[0-9a-f]{64}", report[k]) for k in ("executable", "archive")), "invalid hashes")
    same = report["executable"] == m["executable"] and report["archive"] == m["artifacts"][NAMES[1]]["sha256"]
    require(same == (report["first_difference"] is None), "inconsistent comparison")
    if tools != m["tools"]:
        return "functional-only"
    return "identical" if same else "different"


def main():
    m = validate(HERE)
    if len(sys.argv) == 3 and sys.argv[1] == "compare":
        verdict = compare(json.loads(Path(sys.argv[2]).read_text()), m)
        print(verdict)
        return int(verdict != "identical")
    require(len(sys.argv) == 1, "usage: python3 verify_mac.py [compare REPORT.json]")
    require(not Path("report.json").exists(), "move the previous report.json before running again")
    report = dict(schema=1, revision=m["revision"], candidate=BASE, profile=PROFILE, target=TARGET,
                  manifest=sha(dump(m).encode()), inputs=m["artifacts"], functional=False,
                  utc=dt.datetime.now(dt.timezone.utc).isoformat(), first_difference=None)
    stage = "inputs"
    try:
        with tempfile.TemporaryDirectory(prefix="rustic verification ") as d:
            base = Path(d).resolve()
            src, ref = [unpack(HERE / n, base, m["revision"]) for n in NAMES]
            require(digest(src / "release/verify_mac.py") == digest(HERE / "verify_mac.py"), "launcher mismatch")
            require({k: digest(src / k) for k in LOCKS} == m["locks"], "lock mismatch")
            report["reference"] = digest(ref / "bin/rustic-auto")
            require(report["reference"] == m["executable"], "reference executable mismatch")
            stage = "toolchain"
            report["tools"] = versions()
            stage = "reference"
            exercise(ref, base / "first")
            stage = "build"
            out, archive = build(src, base / "new", report["tools"])
            exe = out / "bin/rustic-auto"
            report.update(executable=digest(exe), archive=digest(archive),
                          first_difference=difference("bin/rustic-auto", ref / "bin/rustic-auto", exe)
                          or difference(archive.name, HERE / archive.name, archive))
            stage = "rebuilt"
            exercise(out, base / "second")
            report["functional"] = True
        report["result"] = compare(report, m)
    except Exception as exc:
        # Keep local paths and captured diagnostics out of the export.
        report.update(result="failed", failure=stage, error=type(exc).__name__)
        raise
    finally:
        with Path("report.json").open("x") as f:
            f.write(dump(report))
    print(report["result"])
    return int(report["result"] != "identical")


if __name__ == "__main__":
    sys.exit(main())
