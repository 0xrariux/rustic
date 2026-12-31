"""Conserver des extraits de l'assembleur des mêmes sources, hors chronomètre."""
from pathlib import Path
import re
import os
import subprocess as sp
from corpus import HERE
from build import digest

def main():
    os.chdir(HERE)
    args="cargo rustc --release --no-default-features --locked --offline --bin bench-native -- --emit=asm"
    sp.run(args.split(),check=True)
    files=sorted(Path("target/release").rglob("bench_native*.s"))
    if not files:
        raise RuntimeError("assemblage introuvable")
    asm="\n".join(p.read_text() for p in files)
    evidence=[args,sp.check_output(["rustc","-V"],text=True).strip(),
              "SHA-256 du binaire chronométré "+digest(Path("target/bin/deps/bench-native"))]
    for title,rx,after,before in [
        ("Entier",r"\bmov\s+w\d+, #65521\nLBB\w+:\n\s*ldr[^\n]+\n\s*mov\s+w\d+, #89\nLBB\w+:\n\s*madd",15,5),
        ("Physique",r"\bfmul\s+d\d+,",15,3),
        ("Appels séquentiels",r"(?:\s*bl\s+\w+competitive1h\n){9}",1,0),
        ("Décisions vectorisées",r"\bmovi\.4s\s+v\d+, #25",68,4)]:
        m=re.search(rx,asm)
        if not m:
            raise RuntimeError("réexaminer "+title)
        lines=asm[:m.start()].splitlines()
        end=asm[m.start():].strip().splitlines()[:after+m.group().count("\n")]
        extract="\n".join(lines[-before-1:-1]+end)
        if "/Users/" in extract:
            raise RuntimeError("chemin absolu")
        evidence.extend(["",title,extract])
    (HERE/"results/native-assembly.txt").write_text("\n".join(evidence)+"\n")

if __name__=="__main__":
    main()
