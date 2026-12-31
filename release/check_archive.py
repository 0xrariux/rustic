"""Check a local Git archive and the release README without running Markdown as code."""
import csv
from decimal import Decimal, ROUND_HALF_UP
import json
from pathlib import Path
import re
import shlex
import shutil
import struct
import subprocess as sp
import sys
import tarfile
import tempfile
from urllib.parse import unquote
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
FENCE = chr(96)*3


def check(ok, label):
    if not ok:
        raise ValueError(label)


def links(root):
    count = 0
    anchors = {}
    files = [root/"README.md", root/"CHANGELOG.md", root/"design/brand/README.md",
             root/"benchmarks/competitive/README.md", *(root/"docs").rglob("*.md"),
             *(root/"release").glob("*.md")]
    for page in files:
        text = page.read_text()
        targets = re.findall(r"\]\(([^ )]+)\)|(?:href|src)=\"([^\"]+)\"", text)
        for md, html in targets:
            link = unquote(md or html)
            if link.startswith(("https://", "http://")):
                continue
            path, _, fragment = link.partition("#")
            dest = page if not path else (page.parent/path).resolve()
            check(dest.is_relative_to(root) and dest.exists(), (page.name, link))
            # macOS can resolve incorrect case even when a Linux checkout cannot.
            parent = root
            for component in dest.relative_to(root).parts:
                check(component in {f.name for f in parent.iterdir()}, (page.name, link))
                parent /= component
            if fragment and dest.suffix == ".md":
                if dest not in anchors:
                    body = dest.read_text()
                    heads = re.findall(r"^#+\s+(.+)$", body, re.M)
                    anchors[dest] = {re.sub(r"[^\w -]", "", h.lower()).replace(" ", "-") for h in heads}
                    anchors[dest].update(re.findall(r'<a (?:id|name)="([^"]+)"',body))
                check(fragment in anchors[dest], (page.name, link))
            count += 1
    print(count, "local paths and anchors verified", flush=True)


def inspect(root, paths):
    forbidden = re.compile(r"(^|/)(target|__pycache__|\.git|\.DS_Store|\.env|id_rsa)(/|$)|"
                           r"\.(blend\d+|zip|pyc|pfx|pem|key|o|rlib|rmeta|dylib|swp)$")
    secret = re.compile(rb"-----BEGIN (?:OPENSSH |RSA |EC )?PRIVATE KEY-----|"
                        rb"(?:gh[pousr]_|github_pat_)[a-zA-Z0-9_]{24,}|AKIA[A-Z0-9]{16}|"
                        rb"https?://[^/\s:]+:[^/\s@]+@|/Users/[\w.-]+/|/private/var/folders/[\w.-]+/")
    for path in paths:
        check(not forbidden.search(path), ("unwanted file",path))
        data = (root/path).read_bytes()
        if path.endswith(".blend") and shutil.which("zstd"):
            data = sp.check_output(["zstd","-qdc",root/path])
        check(not secret.search(data), ("review before sharing",path))
    brand = root/"assets/brand"
    for filename, expected in [("rustic.png",(1024,1024,8,6)), ("rustic-social.png",(1280,640,8,2))]:
        img = (brand/filename).read_bytes()
        check(img.startswith(b"\x89PNG\r\n\x1a\n") and struct.unpack(">IIBB",img[16:26])==expected,filename)
        if expected[-1] == 2:
            check(len(img)<1_000_000,filename)
    svg = ET.parse(brand/"rustic.svg").getroot()
    check(svg.attrib.get("fill")=="#ED5B25" and len(svg)==2 and
          all(p.tag=="{http://www.w3.org/2000/svg}path" and set(p.attrib)=={"d"} for p in svg),"flat mark")
    links(root)


def verify_table(root, readme):
    with (root/"benchmarks/competitive/results/statistics.csv").open() as fp:
        data = {(r["engine"],r["campaign"],r["metric"]):Decimal(r["median_ns"])
                for r in csv.DictReader(fp) if r["case"]=="hvac" and r["horizon"]=="0"}
    for e, name in [("native","Rust, compiled"),("ast","Rustic AST"),("vm","Rustic VM"),
                    ("rhai","Rhai AST"),("rune","Rune"),("mimas","Mimas"),("lua","Lua")]:
        line = next(row for row in readme.splitlines() if row.startswith("| "+name))
        cells = line.split("|")[2:5]
        for field, cell in zip(["combined" if e=="mimas" else "prep","direct","hot"],cells,strict=True):
            if field=="prep" and e=="native":
                check(cell.strip()=="N/A","native prep")
                continue
            for campaign, value in zip(["1","2"],cell.replace("combined","").split("/"),strict=True):
                quoted = Decimal(value.strip().replace(",",""))
                measured = data[e,campaign,field]/(1 if field=="hot" else 1000)
                check(measured.quantize(quoted, rounding=ROUND_HALF_UP)==quoted,(name,campaign,field))
    with (root/"benchmarks/competitive/results/ratios.csv").open() as fp:
        savings = {r["campaign"]: 100 * (1 - 1 / Decimal(r["median"]))
                   for r in csv.DictReader(fp) if r["case"]=="hvac" and r["metric"]=="hot"
                   and r["engine"]=="lua" and r["denominator"]=="vm"}
    check(set(savings)=={"1","2"} and all(round(p)==31 for p in savings.values())
          and "about 31% less time per tick than Lua" in readme, "paired warm HVAC comparison")
    print("HVAC table and paired comparison checked against both campaigns", flush=True)


def thermostat(root, readme, run):
    rule = root/"examples/rules/heating.rs"
    original = rule.read_text()
    snippets = re.findall(FENCE+r"rust\n(.*?)\n"+FENCE,readme,re.S)
    check(snippets==[original.rstrip()], "heating rule")
    notes = (root/"release/v0.1.0.md").read_text()
    checkout = ("git clone --depth 1 --branch v0.1.0 https://github.com/0xrariux/rustic.git\n"
                "cd rustic\ncargo run --release --example embed")
    for page in (readme, notes):
        check(re.findall(FENCE+r"sh\n(.*?)\n"+FENCE,page,re.S)==[checkout], "quick start")
    check('git = "https://github.com/0xrariux/rustic.git", tag = "v0.1.0"' in readme, "Cargo tag")
    check('src="assets/brand/rustic.png"' in readme, "README logo")
    for path in re.findall(r"https://(?:github.com/0xrariux/rustic/blob|raw.githubusercontent.com/0xrariux/rustic)/v0\.1\.0/([^ )]+)", notes):
        check((root/path).is_file(), path)
    out = run("cargo","run","--release","--example","embed")
    check(out=="occupied=true adjustment=7\noccupied=false adjustment=0" and out in readme, "embed")
    # Edit only the temporary archive. Run the existing host binary without Cargo.
    try:
        rule.write_text(original.replace("= 19;", "= 21;"))
        changed = run("target/release/examples/embed")
        check(changed=="occupied=true adjustment=9\noccupied=false adjustment=0", "rule edit")
    finally:
        rule.write_text(original)
    print("Thermostat changed from 7 to 9 without rebuilding the host", flush=True)


def smoke(root):
    def run(*cmd):
        result = sp.run(cmd, cwd=root, text=True, capture_output=True)
        if result.returncode:
            print(result.stderr[-1200:])
            raise RuntimeError(cmd)
        return result.stdout.strip()

    readme = (root/"README.md").read_text()
    verify_table(root,readme)
    thermostat(root,readme,run)
    meta = json.loads(run("cargo","metadata","--no-deps","--format-version","1","--locked"))
    p, = meta["packages"]
    check((p["name"],p["version"],p["edition"],p["rust_version"],p["dependencies"],p["publish"])==
          ("rustic-script","0.1.0","2021","1.74",[],[]),"core metadata")
    check({("rustic-script","bin"),("rustic_script","lib")}<=
          {(t["name"],t["kind"][0]) for t in p["targets"]},"targets")
    cli = "target/release/rustic-script"
    hvac = "tick returned [3, 0, 1], host calls 4"
    cmds = [
        "cargo build --release --features bytecode",
        cli+" run examples/errors.rs none --engine ast",
        cli+" run examples/errors.rs none --engine bytecode",
        "rustc --edition=2021 -C overflow-checks=yes examples/errors.rs -o target/errors-native",
        "target/errors-native",
        cli+" run tests/data/hvac.rs hvac --engine bytecode",
    ]
    guide = (root/"docs/using-rustic.md").read_text()
    blocks = re.findall(FENCE+r"sh\n(.*?)\n"+FENCE,guide,re.S)
    check("\n".join(cmds[:-1]) in blocks and cmds[-1] in blocks, "CLI guide commands")
    for cmd in cmds:
        out = run(*shlex.split(cmd))
        check(out==hvac and out in guide if cmd==cmds[-1] else not out, cmd)
        print("OK",cmd,flush=True)
    for cmd, expected in [("cargo test",224), ("cargo test --features bytecode",260)]:
        out = run(*shlex.split(cmd))
        numbers = re.findall(r"test result: ok. (\d+) passed; (\d+) failed; (\d+) ignored",out)
        totals = tuple(sum(map(int,n)) for n in zip(*numbers))
        check(totals==(expected,0,2),(cmd,totals))
        print("OK",cmd,flush=True)
    for engine in ("ast","bytecode"):
        check(not run(cli,"run","examples/demo.rs","none","--engine",engine),"Point")
        check(run(cli,"run","tests/data/hvac.rs","hvac","--engine",engine)==hvac,"HVAC")
        check(not run(cli,"run","docs/m5/limits.rs","none","--engine",engine),"limits")
    for name in ("examples/demo.rs","docs/m5/limits.rs"):
        run("rustc","--edition=2021","-C","overflow-checks=yes",name,"-o","target/native")
        run("target/native")
    run(sys.executable,"benchmarks/competitive/check_delivery.py")
    print("Point, limits, HVAC, benchmark and README smoke checks passed")


def main():
    ref = sys.argv[1] if len(sys.argv)>1 else "HEAD"
    sha = sp.check_output(["git","rev-parse","--verify","--end-of-options",ref+"^{commit}"],
                          cwd=ROOT, text=True).strip()
    with tempfile.TemporaryDirectory() as work:
        root = Path(work).resolve()/"rustic"
        archive = root.with_suffix(".tar")
        sp.run(["git","archive","--format=tar","-o",archive,sha],cwd=ROOT,check=True)
        with tarfile.open(archive) as tar:
            paths = [m.name for m in tar if m.isfile()]
            check(all((m.isfile() or m.isdir()) and not Path(m.name).is_absolute()
                      and ".." not in Path(m.name).parts for m in tar),"unsafe archive member")
            tar.extractall(root)
        print(sha,len(paths),"files",archive.stat().st_size,"bytes",flush=True)
        inspect(root,paths)
        smoke(root)


if __name__=="__main__":
    main()
