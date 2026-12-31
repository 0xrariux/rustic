"""Validation normale, traces indépendantes et contrôles des échantillons."""
import hashlib, math, struct, subprocess as sp
from collections import Counter
from corpus import CASES, ALL, HERE, SAMPLES, UNIT, SEEDS, kind, rows

MASK=(1<<64)-1
BIN=HERE/"target/bin/deps"
OUT=HERE/"results"

def command(engine,case,mode,count=1):
    binary="rustic" if engine in ("ast","vm") else engine
    return [BIN/("bench-"+binary),engine,case,kind(case),mode,str(count)]

def execute(*args):
    return sp.check_output(command(*args),text=True)

def compatible(e,c):
    return not c.startswith("wide_") or e in ALL[:3]

def require(ok,detail):
    if not ok:
        raise ValueError(detail)

def real(x):
    return struct.unpack("<d",struct.pack("<Q",x))[0]

def compare(k,y,ref,detail):
    if k in ("physics","batch_fp"):
        require(math.isfinite(real(y[0])) and abs(real(y[0])-real(ref[0]))<=1e-12
                and y[1:]==ref[1:],detail)
    else:
        require(y==ref,detail)

def parse(raw):
    return [(*map(int,p[:4]),"".join(p[4:])) for p in (l.split(" ",4) for l in raw.splitlines())]

def branch(a,b):
    if not b and a>10: return 0,0
    if a<19: return 1,19-a
    if a>25: return 2,25-a
    return 3,0

def oracle(c,lines):
    k=kind(c)
    corpus=list(rows(c))
    n=len(corpus)
    require(len(lines)==n+len(list(rows(c,True))),c)
    for idx, (inp,(a,b,d,count,trace)) in enumerate(zip(corpus+list(rows(c,True)),lines)):
        v=inp[4:]
        if k in ("decisions","batch_dec"):
            br=[branch(*v[j:j+2]) for j in range(0,len(v),2)]
            require(trace=="".join(f"m{i};" for i,_ in br) and a==sum(x for _,x in br)&MASK,c)
        if k in ("report","wide"):
            x,y,l=v
            out=(1,0) if l<2 else (2,0) if not x else (2,1) if not y else (0,x+y)
            require((a,b+(d<<64))==out,c)
            require(trace==("" if l<2 else "m0;" if not x else "m0;m1;"),c)
            if idx>=n: require(out==SAMPLES[idx-n][1],c)
        if k in ("host1","host9"):
            x=v[0]
            t=""
            for _ in range(int(k[-1])):
                y=(17*x+23)%65521
                t+=f"h{x}={y};"
                x=y
            require(count==int(k[-1]) and t==trace and x==a,c)
        if k.startswith(("cache","copy")) and idx>=n: require((a,b,d)==(0,0,0),c)
        if k=="hvac":
            require(count==(4+(not inp[3] or inp[2]>120) if not inp[0] else int(inp[0]==6)),c)
            require(not (b and d),c)
        if k=="pass": require(a==v[0]+1,c)
        if idx>=n and k in ("integer","host1","host9","physics"):
            u=UNIT[idx-n][("integer","host1","host9","physics").index(k)]
            require(abs(real(a)-u)<=1e-12 if k=="physics" else a==u,c)
    if k=="decisions":
        require(len(Counter(t for *_,t in lines[:n]))==4,c)
    return n

def totals(lines):
    return [sum(r[j] for r in lines)&MASK for j in range(4)]

def check(e,c,ref=None):
    proc=sp.run(command(e,c,"trace"),text=True,capture_output=True,check=True)
    raw=proc.stdout
    residual=int(proc.stderr.strip().split("=")[1]) if e=="grain" else None
    tr=parse(raw)
    normal=parse(execute(e,c,"check"))
    if ref is None: ref=tr
    require(len(tr)==len(ref)==len(normal),(e,c,"longueur"))
    for j,(x,y,z) in enumerate(zip(tr,ref,normal)):
        compare(kind(c),x,y,(e,c,j,x,y))
        compare(kind(c),z[:4],x[:4],(e,c,j,z,x))
    n=oracle(c,tr)
    normal=normal[:n]
    return tr,dict(status="ok",residual=residual,checked=len(tr),n=n,trace_sha256=hashlib.sha256(raw.encode()).hexdigest(),
                   calls=totals(normal)[3],cycle=totals(normal),
                   prefixes={j:totals([normal[i%n] for i in range(j)]) for j in (
                       [1,10,30,100,1000] if c in ("hvac","decisions") else [1])})

def verify(engines=ALL):
    results={}
    for c in CASES+["floor"]:
        ref=None
        results[c]={}
        for e in (["floor"] if c=="floor" else engines):
            if not compatible(e,c):
                results[c][e]=dict(status="unsupported",reason="u128 M5")
                continue
            tr,record=check(e,c,ref)
            if ref is None:
                ref=tr
                if c=="decisions":
                    record["branches"]=dict(Counter(t for *_,t in tr[:256]))
                if c.startswith("batch"):
                    from math import fsum
                    sub={"batch_int":"integer","batch_fp":"physics","batch_dec":"decisions"}[c]
                    s=parse(execute("native",sub,"check"))[:256]
                    if c=="batch_fp":
                        require(abs(real(tr[0][0])-fsum(real(i[0]) for i in s))<=1e-12,c)
                    else: require(tr[0][0]==totals(s)[0],c)
            results[c][e]=record
        print(c,"ok",flush=True)
    return results

if __name__=="__main__":
    print(verify(["native"])["decisions"])
