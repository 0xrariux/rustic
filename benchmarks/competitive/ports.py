"""Conserver les portages lisibles sur disque, avec variantes instrumentées séparées."""
import re
from corpus import HERE, readings

def generate():
    for ext in ["mim","lua","rn","rhai"]:
        root=HERE/"scripts"/ext
        root.mkdir(exist_ok=True)
        def file(k):
            return root/f"{k}.{ext}"
        def save(k,s):
            file(k).write_text(s.strip()+"\n")
        if ext in ("rn","rhai"):
            # Trois grammaires proches, même contrôle de flux.
            for path in sorted((root.parent/"mim").glob("*.mim")):
                k=path.stem
                if ".trace" in k: continue
                src=re.sub(r":(?:\[?\w+\]?)| -> [^{]+(?= \{)","",path.read_text())
                if ext=="rn":
                    src=re.sub(r"(?m)^fn (tick|init|command|run|batch|adjust)\(",r"pub fn \1(",src)
                    if k=="report": src=src.replace("}\n    (","};\n    (")
                    src=src.replace('panic("','panic!("')
                else:
                    if k=="report": src=src.replace("}\n    (","};\n    (")
                    src=src.replace('panic("','throw "').replace('together");','together";')
                    src=re.sub(r"\b([a-z])\.(\d)",r"\1[\2]",src)
                    # Seuls les tuples de valeurs deviennent des tableaux Rhai.
                    src=re.sub(r"(?<![\w])\(([^ \n,()]+(?:\(\"[a-z]+\"\))?,[^()\n]+)\)",r"[\1]",src)
                save(k,src)
            continue
        lua=ext=="lua"
        for n in (32,256):
            for cache in [True,False]:
                k=("cache" if cache else "copy")+str(n)
                values=", ".join(map(str,readings(n)))
                if lua:
                    prefix="local xs = {"+values+"}\nreturn function(n)" if cache else "return function(xs,n)"
                    save(k,prefix+"""
    local sum,count = 0,0
    for i=1,n do
        local x = xs[i]
        if x ~= 0 then sum = sum + x; count = count + 1 end
    end
    return sum,count
end""")
                else:
                    prefix=("const DATA = ["+values+"];\nfn run(n:int) -> (int,int) {\n    let xs = DATA;" if cache
                            else "fn run(xs:[int], n:int) -> (int,int) {")
                    save(k,prefix+"""
    let sum = 0;
    let count = 0;
    let i = 0;
    while i < n {
        let x = xs[i];
        if x != 0 { sum += x; count += 1; }
        i += 1;
    }
    (sum,count)
}""")
        s=file("decisions").read_text()
        for i,branch in enumerate(["temp > 10","temp < 19","temp > 25","else"]):
            if lua: tag=branch+(" then" if i!=3 else " return")
            else: tag=branch+" {"
            s=s.replace(tag,tag.removesuffix(" return")+f" mark({i});"+(" return" if i==3 and lua else ""))
        save("decisions.trace",s)
        save("report.trace",file("report").read_text().replace("if x == 0","mark(i);\n    if x == 0"))
        for sub,k,t in [("integer","batch_int","int"),("physics","batch_fp","float"),
                        ("decisions","batch_dec","int"),("decisions.trace","batch_dec.trace","int")]:
            src=file(sub).read_text()
            zero="0" if t=="int" else "0.0"
            if lua:
                call="adjust(a[2*i+1], a[2*i+2] ~= 0)" if "dec" in k else "run(a[i+1])"
                save(k,src.rsplit("\nreturn ",1)[0]+f"""
return function(a)
    local sum = {zero}
    for i=0,255 do sum = sum + {call} end
    return sum
end""")
            else:
                call="adjust(a[2*i], a[2*i+1] != 0)" if "dec" in k else "run(a[i])"
                save(k,src+f"""
fn batch(a:[{t}]) -> {t} {{
    let sum = {zero};
    let i = 0;
    while i < 256 {{ sum += {call}; i += 1; }}
    sum
}}""")
    for ext in ["rn","rhai"]:
        # Appliquer les mêmes sondes aux fonctions dérivées.
        for k in ("decisions","report","batch_dec"):
            base=HERE/"scripts"/ext/f"{k}.{ext}"
            s=base.read_text().replace("if x == 0","mark(i);\n    if x == 0")
            for i,branch in enumerate(["temp > 10","temp < 19","temp > 25","else"]):
                if k!="report": s=s.replace(branch+" {",branch+f" {{ mark({i});")
            base.with_name(f"{k}.trace.{ext}").write_text(s)
if __name__=="__main__": generate()
