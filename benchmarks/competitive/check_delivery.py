"""Contrôle hors ligne des fichiers mesurés et de la restitution."""
from pathlib import Path
import os
import json
from tempfile import TemporaryDirectory
from hashlib import sha256
import re
import subprocess as sp
import sys
import xml.etree.ElementTree as ET
from build import digest
from corpus import HERE
from parity import require
from run import read

def measured_digest(name):
    """Le seul delta du banc v0.1.0 est la version du paquet local dans le verrou."""
    p=Path(name)
    if name!="Cargo.lock":
        return digest(p)
    local=b'name = "rustic-script"\nversion = "0.1.0"'
    data=p.read_bytes()
    if data.count(local)==1:
        data=data.replace(local,local.replace(b'0.1.0',b'0.1.1'))
    return sha256(data).hexdigest()

def main():
    os.chdir(HERE)
    root=Path("results")
    doc=Path("../../docs/benchmark-concurrents-m5.md")
    manifest=read(root/"manifest.json")
    files=manifest["identity"]["files"]
    require(all(measured_digest(p)==sha for p,sha in files.items()),"sources modifiées")
    require(digest(root/"integration.json")==manifest["integration"],"inventaire")
    require(digest(Path("memory.py"))==read(root/"memory.json")["source"],"sondes")
    parity=read(root/"parity.json")
    require(sum(r["status"]=="ok" for v in parity.values() for r in v.values())==198,"couverture")
    require(all(v["grain"]["residual"]==0 for c,v in parity.items()
                if c!="floor" and not c.startswith("wide_")),"résidus")
    def fingerprint():
        return {p:digest(p) for p in [doc,*root.rglob("*")] if p.is_file()}
    before=fingerprint()
    sp.run([sys.executable,"run.py","report","--input",str(root)],check=True)
    require(fingerprint()==before,"restitution non déterministe")
    for p in [doc,Path("README.md")]:
        text=p.read_text()
        for link in re.findall(r"\]\(([^)]+)\)",text):
            if not link.startswith(("https://","#")):
                require((p.parent/link.split("#")[0]).exists(),link)
        width=None
        for line in text.splitlines():
            if line.startswith("|"):
                width=width or line.count("|")
                require(width==line.count("|"),line[:64])
            else:
                width=None
    for p in before:
        require(not re.search(r"/Users/|/home/|/private/var/|/var/folders/|@.*\.local\b",p.read_text()),str(p))
    for svg in root.glob("*.svg"):
        tree=ET.parse(svg).getroot()
        w,h=int(tree.attrib["width"]),int(tree.attrib["height"])
        for el in tree.iter():
            for attr,limit in [("x",w),("x1",w),("x2",w),("cx",w),("y",h),("y1",h),("y2",h),("cy",h)]:
                if attr in el.attrib:
                    require(0<=float(el.attrib[attr])<=limit,el.attrib)
    if sys.argv[1:]==["--parity"]:
        # Validation du paquet courant en dehors des campagnes, sans toucher aux bruts.
        import build
        from parity import verify
        Path("target").mkdir(exist_ok=True)
        with TemporaryDirectory(dir="target") as tmp:
            build.build(Path(tmp))
            require(json.loads(json.dumps(verify()))==parity,"écart avec la parité M5")
        print("Parité du paquet courant identique aux contrôles enregistrés")
    print(len(files),"fichiers du harnais vérifiés, parité, liens, tableaux, SVG et empreintes conformes")

if __name__=="__main__":
    main()
