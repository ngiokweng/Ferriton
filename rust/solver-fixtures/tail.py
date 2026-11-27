"""Add native API boundary and three-variable enumeration coverage as an exact suffix."""

import json
from pathlib import Path
import sys

ROOT=Path(__file__).resolve().parents[2]
sys.path.insert(0,str(ROOT / "rust/reference"))
from solver import scenario

items=[]
for backend in ("z3","bitwuzla"):
    base=dict(backend=backend,op="evaluate",arch=1,width=8,expr=["integer","123"],limit=4,timeout=0,memory=0,values=["0","0","0"])
    for op in ("evaluate","simplify"): items.append(dict(base,op=op))
    expr=["land"]+[["bvult",["var",i],["bv","3",8]] for i in range(3)]
    for arch in (1,2): items.append(dict(base,op="models",arch=arch,expr=expr))
rows=[dict(fn="scenario",args=[json.dumps(arg,separators=(",",":"))]) for arg in items]
first=[scenario(*r["args"]) for r in rows]
assert first==[scenario(*r["args"]) for r in rows]
fixtures=ROOT / "rust/solver-fixtures"
(fixtures / "complete-inputs.jsonl").write_bytes((fixtures / "extended-inputs.jsonl").read_bytes()+"".join(json.dumps(row)+"\n" for row in rows).encode())
(fixtures / "tail-preflight.json").write_text(json.dumps(dict(cases=len(rows),repeat_differences=0),indent=2)+"\n")
print(len(rows),"tail scenarios repeat exactly")
