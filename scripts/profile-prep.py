"""Profile a committed tree. Only the second temporary build repeats verification."""
import argparse
import csv
from pathlib import Path
import platform
import re
from statistics import median
import subprocess as sp
import tempfile


def output(*args):
    return sp.check_output(args, text=True).strip()


def build(path, repeat):
    root = path / 'src/bytecode/compile.rs'
    if repeat:
        src = root.read_text()
        assert src.count('c.verify(start)?;') == 1
        root.write_text(src.replace('c.verify(start)?;',
            'for _ in 0..17 { core::hint::black_box(&c).verify(start)?; }'))
    lib = path / 'librustic_script.rlib'
    rust = ['rustc', '--edition=2021', '-O']
    sp.run([*rust, '--crate-name=rustic_script', '--crate-type=rlib', '--cfg',
            'feature="bytecode"', path/'src/lib.rs', '-o', lib], check=True)
    exe = path / ('repeat' if repeat else 'normal')
    flags = ['--cfg', 'repeat_validation'] if repeat else []
    if 'pub fn initial_capacity(' in (path/'src/bytecode/mod.rs').read_text():
        flags.extend(['--cfg', 'growable'])
    sp.run([*rust, 'scripts/profile-prep.rs', '--extern', f'rustic_script={lib}',
            *flags, '-o', exe], check=True)
    return exe


def sample(exe, name):
    return {k: float(v) for k, v in re.findall(r'(\w+)=([\d.]+)', output(exe, name))}


parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('revision')
parser.add_argument('csv', type=Path)
parser.add_argument('--machine', default=platform.platform())
args = parser.parse_args()
rev = output('git', 'rev-parse', args.revision)
rust = output('rustc', '-V')
rows = []
Path('target').mkdir(exist_ok=True)
with tempfile.TemporaryDirectory(dir='target') as folder:
    data = sp.check_output(['git', 'archive', rev, 'src'])
    sp.run(['tar', '-xf', '-', '-C', folder], input=data, check=True)
    builds = [build(Path(folder), flag) for flag in (False, True)]
    for i in range(16):
        for name in ('compute', 'decisions', 'host', 'hvac'):
            pair = {exe: sample(exe, name) for exe in (builds if i % 2 == 0 else builds[::-1])}
            row = pair[builds[0]]
            extra = pair[builds[1]]['compile_ns']
            verify = (extra - row['compile_ns']) / 16
            rows.append(dict(revision=rev, machine=args.machine, rustc=rust, pair=i+1,
                             case=name, **row, repeated_ns=extra, verify_est_ns=round(verify, 2),
                             emit_est_ns=round(row['compile_ns']-verify, 2)))
with args.csv.open('w', newline='') as f:
    w = csv.DictWriter(f, fieldnames=rows[0], lineterminator='\n')
    w.writeheader()
    w.writerows(rows)
for name in dict.fromkeys(r['case'] for r in rows):
    print(name, {k: round(median(r[k] for r in rows if r['case'] == name), 2)
                 for k in rows[0] if k.endswith(('_ns', '_bytes'))})
