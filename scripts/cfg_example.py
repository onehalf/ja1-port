#!/usr/bin/env python3
"""Writes ja1.cfg.example from the option table OPTS in port/ja1front/src/config.rs.

  scripts/cfg_example.py           rewrite the file (the order of the rows stays, a new option goes after its neighbour)
  scripts/cfg_example.py --check   exit 1 when the file is out of date
"""
import os
import re
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
CFG = os.path.join(ROOT, "ja1.cfg.example")
STR = r'"((?:[^"\\]|\\.)*)"'

src = open(os.path.join(ROOT, "port/ja1front/src/config.rs"), encoding="utf-8").read()
named = {}
for m in re.finditer(r"const (\w+): &\[\(&str, &str, &str\)\] = &\[(.*?)\];", src, re.S):
    named[m[1]] = m[2]
opts = {}
for m in re.finditer(r'\bOpt \{ key: "(\w+)", cat: Cat::(\w+),(.*?)help: ' + STR, src, re.S):
    body = m[3]
    v = re.search(r"values: (?:&\[(.*?)\]|([\w:]+))[,\s]", body, re.S)
    if not v:                       # an Opt of a unit test
        continue
    default = int(re.search(r"\bdefault: (\d+)", body)[1])
    vals = [x[0] for x in re.findall(r"\(" + STR + r",\s*" + STR + r",\s*" + STR + r"\)", v[1] or named[v[2].split("::")[-1]])]
    label = re.search(r"label: " + STR, body)[1]
    text = f"# {label}: {m[4]} ({' | '.join(vals)})\n{m[1]} = {vals[default]}\n"
    opts[m[1]] = (m[2].upper(), text.replace('\\"', '"'))
old = open(CFG, encoding="utf-8").read()
order = [k for k in re.findall(r"^(\w+) = ", old, re.M) if k in opts]
prev = None
for k in opts:
    if k not in order:
        order.insert(order.index(prev) + 1 if prev else 0, k)
    prev = k
out = old[:old.index("# ---- tab ")]
for tab in re.findall(r"^# ---- tab (\w+) ----", old, re.M):
    out += f"# ---- tab {tab} ----\n\n" + "".join(opts[k][1] + "\n" for k in order if opts[k][0] == tab)
out = out.rstrip("\n") + "\n"
if "--check" in sys.argv:
    sys.exit("ja1.cfg.example is out of date: run scripts/cfg_example.py" if out != old else 0)
open(CFG, "w", encoding="utf-8").write(out)
print(f"{len(order)} options")
