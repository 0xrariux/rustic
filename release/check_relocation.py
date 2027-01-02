"""Offline Apple Silicon regression for the release recipe and its comparator."""
from pathlib import Path
import os
import shutil
import sys
import tempfile
import uuid

sys.path.insert(0, str(Path(__file__).resolve().parent))
import verify_mac as vm


def identity(exe):
    lines = vm.run("xcrun", "dwarfdump", "--uuid", exe).splitlines()
    vm.require(len(lines) == 1 and "(arm64)" in lines[0], "expected one arm64 slice")
    value = uuid.UUID(lines[0].split()[1])
    vm.require(value.int != 0, "missing executable identity")
    return value


def check(kit, root):
    manifest = vm.validate(kit)
    vm.require(vm.digest(kit / "verify_mac.py") == vm.digest(Path(vm.__file__)),
               "use the recipe matching the authenticated kit")
    origin = Path(vm.run("rustc", "--print", "sysroot")).resolve()
    relocated = root / "Rust copy, arm64"
    vm.require(not root.is_relative_to(origin), "use a temporary directory outside Rust")
    shutil.copytree(origin, relocated)
    for tool in ("rustc", "cargo"):
        a, b = [p / "bin" / tool for p in (origin, relocated)]
        vm.require(not a.samefile(b) and vm.digest(a) == vm.digest(b), "tool copy mismatch")

    src = vm.unpack(kit / vm.NAMES[0], root, manifest["revision"])
    work = root / "build"
    path = os.environ["PATH"]

    def rebuild(toolchain, name, changed=False):
        os.environ["PATH"] = str(toolchain / "bin") + os.pathsep + path
        vm.require(Path(vm.run("rustc", "--print", "sysroot")).resolve() == toolchain,
                   "unexpected compiler sysroot")
        tools = vm.versions()
        vm.require(tools == manifest["tools"], "use the original build tools")
        binary, archive = vm.build(src, work, tools)
        exe = binary / "bin/rustic-auto"
        if changed:
            vm.require(vm.run(exe, "--reader-profile") == "reader-control", "mutation not executed")
        else:
            vm.exercise(binary, work / "smoke")
        raw = work / "target" / vm.TARGET / "release/rustic-auto"
        outputs = (raw, exe, archive)
        print(name, identity(exe), *(vm.digest(p) for p in outputs), flush=True)
        dest = root / name
        work.rename(dest)
        return tuple(dest / p.relative_to(work) for p in outputs)

    first = rebuild(origin, "original")
    second = rebuild(relocated, "relocated")
    # Change an observable string in the temporary source after both clean builds.
    lib = src / "automation/src/lib.rs"
    text = lib.read_text()
    needle = 'println!("stream-reader-v1");'
    vm.require(text.count(needle) == 1, "update the negative control")
    lib.write_text(text.replace(needle, 'println!("reader-control");'))
    control = rebuild(relocated, "control", changed=True)

    for label, b, c in zip(("link output", "executable", "archive"), second, control):
        vm.require(vm.difference(label, b, c) is not None, "undetected change in " + label)
    vm.require(identity(second[1]) != identity(control[1]), "UUID did not track changed content")
    for label, a, b in zip(("link output", "executable", "archive"), first, second):
        diff = vm.difference(label, a, b)
        vm.require(diff is None, f"relocation changed {diff}")
    vm.require(vm.digest(first[1]) == manifest["executable"], "reference executable mismatch")
    vm.require(vm.difference("archive", first[2], kit / vm.NAMES[1]) is None,
               "reference archive mismatch")
    print("Relocation and negative control passed.")


if __name__ == "__main__":
    os.umask(0o077)
    vm.require(len(sys.argv) == 2, "usage: check_relocation.py AUTHENTICATED_KIT_DIRECTORY")
    with tempfile.TemporaryDirectory(prefix="rustic relocation ") as tmp:
        check(Path(sys.argv[1]).resolve(), Path(tmp).resolve())
