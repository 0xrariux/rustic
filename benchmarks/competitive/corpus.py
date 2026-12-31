"""Entrées publiées et sources partagées entre rustc et le sous-ensemble M5."""
import itertools
import struct
from pathlib import Path

HERE = Path(__file__).resolve().parent
DATA = HERE / "inputs"
RUST = HERE / "scripts/rust"
SEEDS = [(7919*j+17) % 65521 for j in range(256)]
KNOWN = [0, 1, 42, 65520]
ENGINES = ["native", "ast", "vm", "rhai", "rune", "mimas", "lua"]
ALL = ENGINES + ["grain"]
ERROR = ["ok", "missing", "first", "second", "ok_var", "first_var", "second_var"]
BATCH = ["batch_int", "batch_fp", "batch_dec"]
CASES = ["pass", "integer", "physics", "decisions", "host1", "host9",
         "cache32", "cache256", "copy32", "copy256", "hvac", "path",
         *ERROR, *BATCH, *["wide_"+k for k in ERROR]]
COMMANDS = ["mode off", "mode heat", "mode cool", "mode auto", "room_temp"]
SAMPLES = [([], (1,0)), ([7], (1,0)), ([0], (1,0)), ([0,0], (2,0)),
           ([7,0], (2,1)), ([20,22], (0,42)), ([2**64-1,1], (0,2**64))]
UNIT = [(42228,23,24461,0.5098585315783348), (9244,40,1596,0.5098582307198272),
        (32841,737,46946,0.5098458955210142), (9691,6,47326,0.4901462821577872)]

def bits(x):
    return struct.unpack("<Q",struct.pack("<d",x))[0]

def kind(case):
    if case.startswith("wide_"):
        return "wide"
    if case in ERROR:
        return "report"
    return "hvac" if case == "path" else case

def decision(s):
    return [s%32+2, int((s//32)%2 == 0)]

def readings(n, j=0):
    return [0 if (i+j)%5 == 0 else SEEDS[(i+j)%256] for i in range(n)]

def rows(case, extra=False):
    k = kind(case)
    # Quatre champs de service (action, valeur capteur, âge, connu), puis ABI M5.
    plain = [0]*4
    if k == "hvac":
        if extra:
            return
        if case == "path":
            yield [1,0,0,0]
            for i in range(5):
                yield [2+i,0,0,0,2,0,1]
        temps = [1849,1850,1899,1900,2049,2050,2099,2100,2101,2150,2151]
        for mode, old, hour, t, (age,known) in itertools.product(
                range(4),range(3),[5,6,21,22],temps,[(120,1),(121,1),(0,0)]):
            yield [0,bits(t/100),age,known,1000000,1,2026,7,16,hour,0,0,
                   mode,int(old==1),int(old==2)]
        return
    if case in BATCH:
        if not extra:
            if k=="batch_int":
                yield plain+SEEDS
            elif k=="batch_fp":
                yield plain+[bits(s/65536) for s in SEEDS]
            else:
                yield plain+[v for s in SEEDS for v in decision(s)]
        return
    if k in ("report","wide"):
        def pair(xs):
            return plain + (xs+[0,0])[:2]+[len(xs)]
        if extra:
            for xs,_ in SAMPLES[:7 if k=="wide" else 6]:
                yield pair(xs)
        else:
            for i,s in enumerate(SEEDS):
                a, b = 1+s%65520, 1+SEEDS[(i+37)%256]%65520
                yield pair(dict(ok=[20,22],missing=[0],first=[0,0],second=[7,0],
                                ok_var=[a,b],first_var=[0,b],second_var=[a,0])[case.removeprefix("wide_")])
        return
    for j,s in enumerate(KNOWN if extra else SEEDS):
        if k.startswith(("cache","copy")):
            n = 32 if k.endswith("32") else 256
            yield plain+([] if k.startswith("cache") else readings(n,j))+[0 if extra else n]
            if extra:
                break
        elif k=="physics":
            yield plain+[bits(s/65536)]
        elif k=="decisions":
            yield plain+decision(s)
        else:
            yield plain+[s]

def generate():
    for d in (DATA,RUST):
        d.mkdir(exist_ok=True,parents=True)
    for case in CASES+["floor"]:
        for suffix,extra in [("",False),(".test",True)]:
            (DATA/(case+suffix)).write_text("".join(" ".join(map(str,r))+"\n" for r in rows(case,extra)))
    def original(file):
        return (HERE.parent.parent/file).read_text().split("fn main()")[0]
    def emit(k,src):
        (RUST/(k+".rs")).write_text(src.strip()+"\n")
    emit("pass","fn run(s:i64) -> i64 { s+1 }")
    emit("integer", """fn run(s:i64) -> i64 {
    let mut x = s;
    let mut i = 0i64;
    while i < 100 { x = (109*x + 89 + i) % 65521; i += 1; }
    x
}""")
    emit("physics","""fn run(mut_x:f64) -> f64 {
    let mut x = mut_x;
    let mut v = 0.0;
    let mut i = 0i64;
    while i < 64 {
        v = 0.875*v + 0.0625*(0.5-x);
        x = x + 0.125*v;
        i += 1;
    }
    x
}""")
    emit("host1","fn run(s:i64) -> i64 { h(s) }")
    emit("host9","""fn run(s:i64) -> i64 {
    let mut i = 0i64;
    let mut x = s;
    while i < 9 { x = h(x); i += 1; }
    x
}""")
    emit("hvac",original("tests/data/hvac.rs"))
    d=original("tests/data/decisions.rs")
    emit("decisions",d)
    for i,branch in enumerate(["temp > 10 {","temp < 19 {","temp > 25 {","else {"]):
        d=d.replace(branch,branch+f" mark({i});")
    emit("decisions.trace",d)
    for k,t in [("wide","u128"),("report","u64")]:
        e=original("examples/errors.rs").replace("u128",t)
        e+=f"fn run(xs:[u64;2], n:usize) -> (u64,{t}) {{ report(&xs[0..n]) }}\n"
        emit(k,e)
        emit(k+".trace",e.replace("if x == 0","mark(i as i64); if x == 0"))
    for n in (32,256):
        body=original("tests/data/telemetry.rs").split("fn measure")[0].replace("u128","u64")
        emit("copy"+str(n),body+f"fn run(xs:[u64;{n}], n:usize) -> (u64,usize) {{ summarize(&xs[0..n]) }}")
        emit("cache"+str(n),body+f"const DATA:[u64;{n}] = {readings(n)};\nfn run(n:usize) -> (u64,usize) {{ let a = DATA; summarize(&a[0..n]) }}")
    for k,sub,t,arg,res,zero in [
            ("batch_int","integer","i64","i64","run(a[i])","0i64"),
            ("batch_fp","physics","f64","f64","run(a[i])","0.0"),
            ("batch_dec","decisions","i32","i32","adjust(a[2*i], a[2*i+1] != 0)","0i32")]:
        length=512 if k=="batch_dec" else 256
        loop=f"""\nfn batch(a:[{arg};{length}]) -> {t} {{
    let mut sum = {zero};
    let mut i = 0usize;
    while i < 256 {{ sum += {res}; i += 1; }}
    sum
}}"""
        for suffix in (["",".trace"] if sub=="decisions" else [""]):
            emit(k+suffix,(RUST/(sub+suffix+".rs")).read_text()+loop)

if __name__=="__main__":
    generate()
