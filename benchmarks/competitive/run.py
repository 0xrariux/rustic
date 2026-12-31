#!/usr/bin/env python3
"""Exécution séquentielle du banc, une ligne JSON atomique par bloc."""
import argparse
import datetime as dt
import json
import math
import os
import random
import subprocess as sp
import time
from pathlib import Path
import build
import corpus
import parity
import ports
from build import write, identity, digest
from corpus import CASES, ENGINES, BATCH, HERE
from parity import MASK, command, require

HORIZONS=[1,10,30,100,1000]
TARGET=125_000_000
SEED=73105
FIELDS="init prep first direct first_calls a b c cycles n ns x y z calls".split()

def now():
    return dt.datetime.now(dt.timezone.utc).isoformat(timespec="milliseconds")

def read(path):
    return json.loads(path.read_text())

def append(path,obj):
    line=json.dumps(obj,ensure_ascii=False,separators=(",",":"))+"\n"
    with path.open("a") as f:
        f.write(line)
        f.flush()
        os.fsync(f.fileno())

def validate(r,record):
    require(record["status"]=="ok" and r["n"]==record["n"],"admission")
    horizon=r["horizon"]
    expected=record["prefixes"][str(horizon or 1)]
    require([r[k] for k in ("a","b","c","first_calls")]==expected,("préfixe",expected,r))
    expected=[(x*r["cycles"])&MASK for x in record["cycle"]]
    require([r[k] for k in ("x","y","z","calls")]==expected,("cumul",expected,r))
    if not horizon:
        require(r["ns"]>0 and r["cycles"]>0,"lot non résolu")

def sample(e,c,mode,count,horizon,record):
    start=now()
    cmd=command(e,c,mode,count)
    proc=sp.run(cmd,text=True,capture_output=True)
    require(not proc.returncode,(e,c,proc.returncode,proc.stdout,proc.stderr[:500]))
    actual,*values=proc.stdout.split()
    require(e==actual,(e,actual))
    r=dict(engine=e,start=start,horizon=horizon,**dict(zip(FIELDS,map(int,values),strict=True)))
    validate(r,record)
    if mode=="hot":
        require(count==r["cycles"],"cycles")
    return r

def plan(seed,quick):
    charges=[(c,0) for c in CASES+["floor"]]+[(c,h) for c in ("decisions","hvac") for h in HORIZONS]
    for campaign in ([0] if quick else [1,2]):
        rng=random.Random(seed+campaign*100003)
        for group in range(1 if quick else 3):
            orders={}
            for c,h in charges:
                base=ENGINES[:3] if c.startswith("wide_") else ENGINES[:]
                rng.shuffle(base)
                offsets=list(range(7))
                rng.shuffle(offsets)
                orders[c,h]=[]
                for j in offsets:
                    shift=(j+group)%len(base)
                    order=base[shift:]+base[:shift]
                    if len(base)==7:
                        order.insert(rng.randrange(8),"grain")
                    if c=="floor": order=["floor"]
                    orders[c,h].append(order)
            for pos in range(1 if quick else 7):
                rng.shuffle(charges)
                for c,h in charges:
                    yield dict(campaign=campaign,block=7*group+pos+1,case=c,
                               horizon=h,order=orders[c,h][pos])

def resume(path,schedule,sha):
    if not path.exists():
        return 0
    data=path.read_bytes()
    if data and not data.endswith(b"\n"):
        cut=data.rfind(b"\n")+1
        append(path.parent/"invalid.jsonl",dict(harness=sha,reason="écriture interrompue",
               partial=data[cut:].decode(errors="replace"),when=now()))
        with path.open("r+b") as f: f.truncate(cut)
    lines=path.read_text().splitlines()
    for b,l in zip(schedule,lines):
        r=json.loads(l)
        require(all(r[k]==v for k,v in b.items()) and r["harness"]==sha and
                [y["engine"] for y in r["rows"]]==b["order"],"ordre de reprise")
    require(len(lines)<=len(schedule),"trop de blocs")
    return len(lines)

def campaign(out,quick,seed):
    verified=read(out/"manifest.json")
    require(verified["identity"]==identity(),"identité ou paramètres différents, choisir --out séparé")
    require(digest(out/"parity.json")==verified["parity"],"parité modifiée")
    ref=read(out/"parity.json")
    sha=verified["identity"]["harness"]
    directory=out/("quick" if quick else "full")
    directory.mkdir(exist_ok=True)
    schedule=list(plan(seed,quick))
    calibration=out/"quick/calibration.json"
    if not quick:
        require((out/"quick/done.json").exists(),"quick requis")
        require(read(out/"quick/config.json")["seed"]==seed,"graine modifiée")
        require(digest(calibration)==read(out/"quick/done.json")["calibration"],"calibration modifiée")
    config=dict(seed=seed,identity=verified["identity"],target_ns=TARGET,clock="std::time::Instant",
                warm_cycles=3,blocks=1 if quick else 21,campaigns=1 if quick else 2,
                quick=quick,parity=verified["parity"],horizons=HORIZONS,
                calibration=None if quick else digest(calibration))
    cfg=directory/"config.json"
    if cfg.exists(): require(read(cfg)==config,"protocole différent")
    else: write(cfg,config)
    path=directory/"blocks.jsonl"
    start=resume(path,schedule,sha)
    if quick:
        # Les mesures de la passe courte déterminent seulement les tailles des lots.
        sizes={}
        for line in path.read_text().splitlines() if path.exists() else []:
            b=json.loads(line)
            if not b["horizon"]: sizes[b["case"]]=calibrate(b["rows"])
    else:
        sizes=read(calibration)
    for index in range(start,len(schedule)):
        spec=schedule[index]
        if index and schedule[index-1]["campaign"]!=spec["campaign"]:
            print(now(),"pause entre campagnes",flush=True)
            time.sleep(60)
            require(identity()==verified["identity"],"identité entre campagnes")
        c,h=spec["case"],spec["horizon"]
        block=dict(**spec,harness=sha,rows=[])
        try:
            for e in spec["order"]:
                mode="usage" if h else ("cal" if quick else "hot")
                count=h or (1 if quick else sizes[c][e])
                row=sample(e,c,mode,count,h,ref[c][e])
                block["rows"].append(row)
        except BaseException as ex:
            reason=str(ex).replace(str(HERE),"BENCH").replace(str(Path.home()),"HOME")
            append(directory/"invalid.jsonl",dict(**block,when=now(),reason=type(ex).__name__+" "+reason))
            raise
        if quick and not h: sizes[c]=calibrate(block["rows"])
        append(path,block)
        if quick or (index+1)%10==0 or index+1==len(schedule):
            print(now(),index+1,"/",len(schedule),c,h,flush=True)
    if quick: write(calibration,sizes)
    write(directory/"done.json",dict(completed=now(),blocks=len(schedule),calibration=digest(calibration),
                                     raw=digest(path)))

def calibrate(rows):
    return {r["engine"]:max(1,round(TARGET*r["cycles"]/r["ns"])) for r in rows}

def verify(out):
    corpus.generate()
    ports.generate()
    build.build(out)
    info=identity()
    dest=out/"manifest.json"
    if dest.exists():
        require(info==read(dest)["identity"],"une autre série existe, choisir --out séparé")
    results=parity.verify()
    write(out/"parity.json",results)
    if not dest.exists():
        write(dest,dict(identity=info,verified=now(),parity=digest(out/"parity.json"),
                        integration=digest(out/"integration.json"),grain="control",main=ENGINES))
    require(digest(out/"parity.json")==read(dest)["parity"],"parité non reproductible")

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("action",choices=["verify","quick","full","report","memory"])
    parser.add_argument("--seed",type=int,default=SEED)
    parser.add_argument("--out",type=Path,default=HERE/"results")
    parser.add_argument("--input",type=Path,default=HERE/"results")
    args=parser.parse_args()
    out,source=args.out.resolve(),args.input.resolve()
    os.chdir(HERE)
    out.mkdir(exist_ok=True,parents=True)
    if args.action=="verify": verify(out)
    elif args.action=="report":
        import report
        report.generate(source)
    elif args.action=="memory":
        import memory
        memory.collect(out)
    else: campaign(out,args.action=="quick",args.seed)

if __name__=="__main__": main()
