"""Generate additional reverse-conversion and multi-input queries from source contracts."""

import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]


def requests():
    """Cover symbolic simplifications and model enumeration involving multiple variables."""
    binary = ("bvadd", "bvsub", "bvmul", "bvand", "bvor", "bvxor", "bvnand", "bvnor", "bvxnor",
              "bvshl", "bvlshr", "bvashr", "bvudiv", "bvurem", "bvsdiv", "bvsrem", "bvsmod",
              "bvuge", "bvugt", "bvule", "bvult", "bvsge", "bvsgt", "bvsle", "bvslt", "eq", "distinct")
    for backend in ("z3", "bitwuzla"):
        for width in (8, 32, 65, 128, 512):
            x, y, z = ["var", 0], ["var", 1], ["var", 2]
            def bv(n): return ["bv", str(n), width]
            base = dict(backend=backend, op="simplify", arch=1, width=width, expr=x,
                        limit=4, timeout=0, memory=0, values=["203", "19", "7"])
            exprs = [[op, x, y] for op in binary]
            pred, other = ["bvult", x, y], ["eq", y, z]
            exprs += [["lnot", pred], ["iff", pred, other], ["ite", pred, x, y]]
            exprs += [[op, pred, other] for op in ("land", "lor", "lxor")]
            exprs += [["bvrol", x, 3], ["bvror", x, 3], ["extract", width-2, 1, x],
                      ["reference", ["bvxor", x, y]], ["array", width],
                      ["select", ["store", ["array", width], x, ["bv", "42", 8]], y],
                      ["forall", x, ["bvult", x, bv(3)]]]
            if width < 512: exprs += [["sx", 512-width, x], ["zx", 512-width, x], ["concat", x, y]]
            for expr in exprs:
                yield dict(base, expr=expr)
                yield dict(base, expr=expr, op="evaluate")
            constraints = [["eq", ["bvadd", x, y], bv(42)],
                           ["land", ["bvult", x, bv(3)], ["bvult", y, bv(3)]],
                           ["land", ["eq", x, bv(42)], ["eq", y, bv(7)], ["eq", z, bv(9)]],
                           ["lor", ["eq", x, bv(1)], ["eq", y, bv(2)]]]
            for expr in constraints:
                for op in ("model", "models", "sat"):
                    yield dict(base, op=op, expr=expr)
        for expr in ("invalid", ["var", 3]):
            yield dict(base, op="evaluate", expr=expr)


def main():
    """Check new native observations twice and retain original inputs as an exact prefix."""
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from solver import scenario
    rows = [dict(fn="scenario", args=[json.dumps(r, separators=(",", ":"))]) for r in requests()]
    first = [scenario(*r["args"]) for r in rows]
    second = [scenario(*r["args"]) for r in rows]
    differences = [i for i, (a,b) in enumerate(zip(first,second)) if a != b]
    out = ROOT / "rust/solver-fixtures"
    (out / "extended-preflight.json").write_text(json.dumps(dict(cases=len(rows), repeat_differences=differences),indent=2)+"\n")
    if differences: raise SystemExit("Native model order is not repeatable: " + str(differences))
    (out / "extended-inputs.jsonl").write_bytes((out / "inputs.jsonl").read_bytes() + "".join(json.dumps(r)+"\n" for r in rows).encode())
    print(len(rows), "additional native scenarios repeat exactly")


if __name__ == "__main__":
    main()
