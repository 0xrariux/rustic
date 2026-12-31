"""Contrôles du dépôt livré et chronomètre historique M5, séparés du banc."""
import os, subprocess as sp, runpy, re, tempfile, hashlib, json
from pathlib import Path
from statistics import median

HERE=Path(__file__).resolve().parent
os.chdir(HERE.parents[1])
OUT=HERE/"results"/"history"
OUT.mkdir(parents=True,exist_ok=True)
m5="ade375ab097947070e3488e316ec43e2092e0e27"
base="db9a92c5907733d3d2cdad910764e37b5d4dadeb"
def run(*a):
    return sp.check_output(a,text=True).strip()
run("git","merge-base","--is-ancestor",base,m5)
run("git","diff","--exit-code",m5,"--","src","self","Cargo.toml","Cargo.lock",".cargo","tests","examples","scripts","docs/m5/limits.rs")
log=[m5,run("git","diff","--name-status",base,m5),run("rustc","-Vv"),run("cargo","-V")]
for opts in [[],["--features","bytecode"]]:
    for release in [[],["--release"]]:
        cmd=["cargo","test","--workspace","--locked",*opts,*release]
        out=run(*cmd)
        n=list(zip(*re.findall(r'test result: ok. (\d+) passed; (\d+) failed; (\d+) ignored',out)))
        total=list(map(lambda x:sum(map(int,x)),n))
        assert total==[260 if opts else 224,0,2],total
        log+=[" ".join(cmd),str(total),*[l for l in out.splitlines() if l.startswith(("test hvac::","test wide::","test same_file_"))]]
    log.append(run("cargo","tree","--locked","-e","normal,build,dev",*opts).split(" (")[0])
run("cargo","build","--release","--locked","--features","bytecode")
cli=Path("target/release/rustic-script").resolve()
for f in ("examples/demo.rs","examples/errors.rs","docs/m5/limits.rs"):
    run("rustc","--edition=2021","-C","overflow-checks=yes",f,"-o",HERE/"target/check")
    run(HERE/"target/check")
    log.append(f+" native OK")
for e in ("ast","bytecode"):
    for path in ["examples/demo.rs","examples/errors.rs","docs/m5/limits.rs",*["tests/data/"+s+".rs" for s in ["hvac","tuples","slices","wide","telemetry"]]]:
        api="hvac" if "hvac" in path else "none"
        log.append(f"{e} {path} OK "+run(cli,"run",path,api,"--engine",e))
(OUT/"checks.log").write_text("\n".join(l.rstrip() for l in log)+"\n")
p=runpy.run_path("scripts/bench-m5.py")
b=p["bench"]
rows=[]
with tempfile.TemporaryDirectory(dir=HERE/"target") as tmp:
    from shutil import copytree
    copytree("tests/data",Path(tmp)/"tests/data")
    for case,data in p["drivers"](Path("examples/errors.rs").read_text()):
        (Path(tmp)/f"tests/data/{case}.rs").write_bytes(data)
    original=Path.cwd()
    os.chdir(tmp)
    for i in range(16):
        for case in b["CASES"]:
            for engine in b["ENGINES"][::(-1)**i]:
                rows.append(dict(pair=i+1,revision=m5,input_sha256=hashlib.sha256(Path(f"tests/data/{case}.rs").read_bytes()).hexdigest(),**b["sample"](cli,case,engine)))
    os.chdir(original)
b["write_rows"](OUT/"cli.csv",rows)
for case in b["CASES"]:
    print(case,*(median(r["hot_ns"]/r["iterations"] for r in rows if r["case"]==case and r["engine"]==engine) for engine in b["ENGINES"]))
