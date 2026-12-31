"""Constructions strictement séparées et inventaire d'intégration."""
import hashlib
import json
import os
import platform
import re
import shutil
import subprocess as sp
from pathlib import Path
from corpus import HERE
from parity import BIN, require

M5="ade375ab097947070e3488e316ec43e2092e0e27"
TESTED="db9a92c5907733d3d2cdad910764e37b5d4dadeb"
FILES=["Cargo.lock","Cargo.toml","PROTOCOL.md","src","scripts","inputs","ports.py",
       "corpus.py","parity.py","build.py","run.py"]
TARGETS={"native":"","floor":"","ast-only":"ast","rustic":"vm","rhai":"rhai-ast",
         "grain":"grain","rune":"rune","mimas":"mimas","lua":"lua"}

def write(path,data):
    temp=path.with_suffix(path.suffix+".tmp")
    temp.write_text(json.dumps(data,ensure_ascii=False,indent=2,sort_keys=True)+"\n")
    temp.replace(path)

def cmd(*args):
    return sp.check_output(args,text=True).strip()

def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()

def identity():
    cmd("git","merge-base","--is-ancestor",TESTED,M5)
    cmd("git","merge-base","--is-ancestor",M5,"HEAD")
    cmd("git","diff","--exit-code",M5,"--","../../src","../../Cargo.toml","../../Cargo.lock",
        "../../examples","../../tests","../../scripts","../../self","../../.cargo")
    require(not cmd("git","status","--porcelain","--",*FILES),"harnais modifié")
    sha=cmd("git","log","-1","--format=%H","--",*FILES)
    paths=cmd("git","ls-files","--",*FILES).splitlines()
    manifest={f:digest(Path(f)) for f in paths}
    require(platform.machine()=="arm64" and platform.system()=="Darwin","cible macOS ARM64")
    require("host: aarch64-apple-darwin" in cmd("rustc","-Vv"),"cible Rust")
    return dict(m5=M5,tested=TESTED,harness=sha,protocol=cmd("git","log","-1","--format=%H","--","PROTOCOL.md"),
                files=manifest,binaries={b:digest(BIN/("bench-"+b)) for b in TARGETS},
                system=cmd("uname","-smr"),os=cmd("sw_vers"),python=platform.python_version(),
                rustc=cmd("rustc","-Vv"),cargo=cmd("cargo","-V"),cc=cmd("cc","--version").splitlines()[:2],
                power=cmd("pmset","-g","batt").splitlines()[0],
                hardware=Path("results/hardware.txt").read_text().splitlines())

def build(out):
    require(not any(k in os.environ for k in ("RUSTFLAGS","CARGO_ENCODED_RUSTFLAGS","CFLAGS","CARGO_BUILD_TARGET","CARGO_TARGET_DIR")), "options externes")
    BIN.mkdir(parents=True,exist_ok=True)
    (out/"trees").mkdir(exist_ok=True)
    inventory={}
    for name,feature in TARGETS.items():
        binary="bench-"+("rustic" if name=="ast-only" else name)
        flags=["--locked","--no-default-features"]+(["--features",feature] if feature else [])
        log=HERE/"target"/f"{name}.build"
        args=["cargo","build","--release","--bin",binary,*flags]
        with log.open("w") as stream:
            env=os.environ.copy()
            if name=="lua":
                env["CC_ENABLE_DEBUG_OUTPUT"]="1"
                args.append("-vv")
            ret=sp.run(args,stdout=stream,stderr=sp.STDOUT,env=env)
        if ret.returncode:
            raise RuntimeError(log.read_text()[-2000:])
        exe=BIN/("bench-"+name)
        shutil.copy2("target/release/"+binary,exe)
        require("arm64" in cmd("file",exe),name)
        def tree(*opts):
            return cmd("cargo","tree",*flags,*opts).replace(str(HERE.parents[1]),"RUSTIC")
        features=tree("-e","features","-f","{p} [{f}]")
        (out/"trees"/(name+".txt")).write_text(features+"\n")
        if name in ("rhai","grain"):
            require(('grain' in features)==(name=="grain"),name)
        if name in ("rustic","ast-only"):
            require(("bytecode" in features)==(name=="rustic"),name)
        deps={}
        for edges in ("normal","normal,build"):
            def packages(*opts):
                lines=tree("-e",edges,"--prefix","none","--no-dedupe",*opts).splitlines()
                return sorted({s.split(" (")[0] for s in lines[1:]})
            direct=packages("--depth","1")
            indirect=sorted(set(packages())-set(direct))
            deps[edges]=dict(direct=direct,indirect=indirect)
        dylibs=[s.split(" (")[0].strip() for s in cmd("otool","-L",exe).splitlines()[1:]]
        inventory[name]=dict(bytes=exe.stat().st_size,dylibs=dylibs,dependencies=deps,command=" ".join(args))
        if name=="lua":
            require("lua55" in features and "vendored" in features and not any("lua" in l for l in dylibs),name)
            for logpath in [log, HERE/"target/lua-build.log"]:
                if not logpath.exists(): continue
                lines=logpath.read_text().splitlines()
                comp=[l for l in lines if "lapi.c" in l and '"-O3"' in l and "lua-5.5.1" in l]
                link=[l for l in lines if "rustc-link-lib=static=lua5.5" in l]
                if comp and link:
                    record=re.sub(r'"/[^"]*/([^"/]+)"',r'"…/\1"',comp[0])
                    inventory[name]["C"]=[record,link[0]]
                    break
            if "C" not in inventory[name]:
                print("Pour renouveler la trace C, cargo clean -p mlua-sys --release puis verify")
        print(name,exe.stat().st_size,flush=True)
    write(out/"integration.json",inventory)
