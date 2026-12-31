"""Relevés Darwin indépendants du chronométrage. Une invocation OS par observation."""
import random
from pathlib import Path
import re
import subprocess as sp
from build import identity, write, digest
from parity import ALL, command, require

def collect(out):
    from run import read, validate, now, FIELDS
    verified=read(out/"manifest.json")
    require(identity()==verified["identity"],"identité mémoire")
    reference=read(out/"parity.json")["hvac"]
    def check(e,line):
        actual,*raw=line.split()
        require(actual==e,line)
        r=dict(zip(FIELDS,map(int,raw),strict=True))
        if e!="floor":
            validate(dict(r,horizon=0),reference[e])
        return [r[k] for k in ("x","y","z","calls")]
    def current(e,mode):
        layout={}
        rss={}
        with sp.Popen(command(e,"hvac","mem"+mode,2),text=True,
                      stdout=sp.PIPE,stdin=sp.PIPE) as p:
            try:
                for line in p.stdout:
                    if line.startswith("rss "):
                        key=line.split()[1]
                        rss[key]=int(sp.check_output(["ps","-p",str(p.pid),"-o","rss="]))
                        p.stdin.write("\n")
                        p.stdin.flush()
                    elif line.startswith("layout "):
                        for item in line.split()[1:]:
                            k,v=item.split("=")
                            layout[k]=int(v)
                    else:
                        checksum=check(e,line)
            finally:
                p.stdin.close()
            require(p.wait()==0 and {"ready","warm"}<=rss.keys(),(e,rss))
        return rss,layout,checksum
    def peak(e,mode):
        proc=sp.run(["/usr/bin/time","-l",*command(e,"hvac","peak"+mode,2)],
                    text=True,capture_output=True,check=True)
        peak=int(re.search(r"(\d+)\s+maximum resident set size",proc.stderr).group(1))
        return peak,check(e,proc.stdout)
    series=[(e,"") for e in ["floor",*ALL]]+[("vm","keep")]+[
        (e,"4") for e in ["ast","vm","rhai","grain","rune"]]
    results=[]
    rng=random.Random(73105)
    for rep in range(1,8):
        rng.shuffle(series)
        for e,mode in series:
            rss,layout,checksum=current(e,mode)
            high,other=peak(e,mode)
            require(checksum==other,(e,mode,"résultats"))
            results.append(dict(engine=e,instances=4 if mode=="4" else 1,keep=mode=="keep",
                                repetition=rep,current_KiB=rss,peak_bytes=high,
                                layout_bytes=layout,checksum=checksum))
        print(rep,"/7",flush=True)
    write(out/"memory.json",dict(harness=verified["identity"]["harness"],date=now(),
                                 source=digest(Path(__file__)),rows=results))
