"""Statistiques sans dépendance. Chaque observation reste identifiée par son bloc."""
from collections import Counter, defaultdict
from functools import lru_cache
import csv
import json
import math
import random
import statistics as st
from build import digest
from corpus import BATCH, ENGINES
from parity import require
from run import plan, read, validate

RESAMPLES=10_000
SEEDS={1:731051,2:731052}
PHASES=("init","prep","combined","first","direct")
BASES=("native","vm")

def quantile(ordered,p):
    x=p*(len(ordered)-1)
    j=int(x)
    return ordered[j]+(ordered[math.ceil(x)]-ordered[j])*(x-j)

@lru_cache(maxsize=None)
def draws(campaign,n):
    """Rangs centraux de 10 000 tirages de n blocs, dans l'ordre des ratios.

    Trier les *paires* avant tirage ne change pas la loi du bootstrap.
    Calculer une fois les rangs rééchantillonnés rend la méthode reproductible
    et évite de répéter les mêmes tris pour chaque indicateur.
    """
    rng=random.Random(SEEDS[campaign])
    freq=Counter()
    for _ in range(RESAMPLES):
        ranks=sorted(rng.choices(range(n),k=n))
        freq[(ranks[(n-1)//2],ranks[n//2])]+=1
    return freq

def paired(numerators,denominators,campaign):
    ratios=sorted(numerators[k]/denominators[k] for k in numerators.keys() & denominators.keys()
                  if numerators[k]>0 and denominators[k]>0)
    if not ratios:
        return None
    samples=[]
    for (i,j),n in draws(campaign,len(ratios)).items():
        samples.extend([(ratios[i]+ratios[j])/2]*n)
    samples.sort()
    lo=quantile(samples,.025)
    hi=quantile(samples,.975)
    return dict(n=len(ratios),median=st.median(ratios),lo=lo,hi=hi,cross=lo<=1<=hi)

def operations(case,r):
    cycles=r["cycles"]
    calls=r["n"]*cycles
    if case=="path": return cycles,"parcours"
    if case in BATCH: return calls*256,"calcul"
    if case=="hvac": return calls,"tick"
    return calls,"appel"

def timings(e,c,r):
    """Valeurs homogènes en ns, préparation fusionnée conservée à part."""
    if r["horizon"]:
        return {"usage":r["direct"]}
    useful,_=operations(c,r)
    out={"hot":r["ns"]/useful,"first":r["first"],"direct":r["direct"]}
    if e=="mimas":
        out["combined"]=r["prep"]
    elif e not in ("native","floor"):
        out["init"]=r["init"]
        out["prep"]=r["prep"]
    return out

def admitted(ref,case,r):
    """Même une ligne brute présente doit avoir passé les deux validations."""
    record=ref.get(case,{}).get(r["engine"],{})
    if record.get("status")!="ok":
        return False
    try:
        validate(r,record)
    except (KeyError,ValueError,TypeError):
        return False
    return True

def read_blocks(root,complete=True):
    cfg=read(root/"full/config.json")
    verified=read(root/"manifest.json")
    require(cfg["identity"]==verified["identity"] and
            digest(root/"parity.json")==verified["parity"]==cfg["parity"],"manifestes")
    cal=root/"quick/calibration.json"
    require(digest(cal)==cfg["calibration"],"taille des lots")
    require(digest(root/"quick/blocks.jsonl")==read(root/"quick/done.json")["raw"],"passe rapide")
    ref=read(root/"parity.json")
    sizes=read(cal)
    sha=verified["identity"]["harness"]
    path=root/"full/blocks.jsonl"
    schedule=list(plan(cfg["seed"],False))
    if complete:
        done=read(root/"full/done.json")
        require(done["raw"]==digest(path) and done["blocks"]==len(schedule),"fin de campagne")
    blocks=[json.loads(line) for line in path.read_text().splitlines()]
    require(len(blocks)<=len(schedule) and (not complete or len(blocks)==len(schedule)),"blocs incomplets")
    for spec,b in zip(schedule,blocks):
        require(all(spec[k]==b[k] for k in spec) and b["harness"]==sha,"ordre ou version")
        require(b["order"]==[r["engine"] for r in b["rows"]],"moteur absent ou en double")
        for r in b["rows"]:
            e=r["engine"]
            require(r["horizon"]==b["horizon"],"horizon")
            require(b["horizon"] or r["cycles"]==sizes[b["case"]][e],"cycles modifiés")
            require(admitted(ref,b["case"],r),("résultat invalide",e,b["case"],b["block"]))
    return blocks

def audit(blocks):
    positions=defaultdict(Counter)
    for b in blocks:
        if b["case"]=="floor": continue
        order=[e for e in b["order"] if e in ENGINES]
        for j,e in enumerate(order):
            positions[b["campaign"],b["case"],b["horizon"],e][j]+=1
    for (_,c,_,_),freq in positions.items():
        if c.startswith("wide_"):
            # Trois rotations de longueur sept sur seulement trois moteurs.
            # L'emplacement du passage supplémentaire varie pour chaque rotation.
            require(set(freq)=={0,1,2} and sum(freq.values())==21 and
                    all(6<=n<=9 for n in freq.values()),"annexe")
        else:
            require(freq==Counter({i:3 for i in range(7)}),"rotation")
    return positions

def table(blocks):
    values=defaultdict(dict)
    per_lot={}
    for b in blocks:
        campaign,c,h=b["campaign"],b["case"],b["horizon"]
        for r in b["rows"]:
            e=r["engine"]
            for metric,t in timings(e,c,r).items():
                key=(campaign,c,h,metric,e)
                require(b["block"] not in values[key],"bloc dupliqué")
                values[key][b["block"]]=t
                if metric=="hot":
                    per_lot[key]=operations(c,r)
    stats={}
    for key,by_block in values.items():
        campaign,c,h,m,e=key
        ts=sorted(by_block.values())
        n,unit=per_lot.get(key,(h or 1,"horizon" if h else "phase"))
        row=dict(n=len(ts),zero=ts.count(0),q1=quantile(ts,.25),median=st.median(ts),
                 q3=quantile(ts,.75),ops=n,unit=unit)
        if m=="hot":
            row["rate"]=1e9/row["median"]
            start=[v for j,v in by_block.items() if j<=7]
            end=[v for j,v in by_block.items() if j>14]
            if start and end:
                row["drift"]=st.median(end)/st.median(start)-1
        for base in BASES:
            denom=values.get((campaign,c,h,m,base),{})
            if c!="floor":
                row[base]=paired(by_block,denom,campaign)
        stats[key]=row
    return stats

def divergence(a,b):
    if not a or not b: return "indisponible"
    if (a["median"]-1)*(b["median"]-1)<0: return "inversion"
    if a["cross"] or b["cross"]: return "IC touche 1"
    if a["hi"]<b["lo"] or b["hi"]<a["lo"]: return "IC disjoints"
    return ""

def export(root,stats,positions):
    def save(name,fields,rows):
        with (root/name).open("w",newline="") as f:
            writer=csv.writer(f,lineterminator="\n")
            writer.writerow(fields)
            writer.writerows(rows)
    save("positions.csv",["campaign","case","horizon","engine","position","n"],
         [(*key,pos+1,n) for key,freq in sorted(positions.items()) for pos,n in sorted(freq.items())])
    measures=[]
    ratios=[]
    for key,r in sorted(stats.items()):
        campaign,c,h,m,e=key
        measures.append([*key,*(r.get(field,"") for field in
                       ("n","zero","unit","ops","q1","median","q3","rate","drift"))])
        for base in BASES:
            p=r.get(base)
            if not p: continue
            q=stats.get((3-campaign,c,h,m,e),{}).get(base)
            ratios.append([*key,base,*(p[field] for field in ("n","median","lo","hi","cross")),
                          divergence(p,q) if base!=e else ""])
    fields=["campaign","case","horizon","metric","engine"]
    save("statistics.csv",fields+["n","zero_ns","unit","operations","q1_ns","median_ns","q3_ns",
         "operations_per_s","drift_last7_over_first7_minus_one"],measures)
    save("ratios.csv",fields+["denominator","pairs","median","lo95","hi95","includes_one",
         "comparison_between_campaigns"],ratios)
