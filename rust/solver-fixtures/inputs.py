"""Generate source-derived Solver characterization inputs without expected outputs."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def requests():
    """Yield valid domain inputs covering both backends and native conversion families."""
    for backend in ("z3", "bitwuzla"):
        for width in (1, 8, 16, 32, 64, 65, 128, 256, 512):
            var = ["var", 0]
            def bv(n): return ["bv", str(n), width]
            default = dict(backend=backend, op="evaluate", arch=1, width=width,
                           expr=var, limit=3, timeout=0, memory=0, values=["0", "0", "0"])
            for value in (0, 1, (1 << width)-1, 1 << (width-1)):
                def emit(expr, op="evaluate", **changes):
                    return dict(default, expr=expr, op=op, values=[str(value), "3", "7"], **changes)
                for name in ("bvadd", "bvsub", "bvmul", "bvand", "bvor", "bvxor", "bvnand", "bvnor", "bvxnor",
                             "bvshl", "bvlshr", "bvashr", "bvudiv", "bvurem", "bvsdiv", "bvsrem", "bvsmod",
                             "bvuge", "bvugt", "bvule", "bvult", "bvsge", "bvsgt", "bvsle", "bvslt", "eq", "distinct"):
                    yield emit([name, var, bv(1)])
                    if name in ("bvudiv", "bvurem", "bvsdiv", "bvsrem", "bvsmod"): yield emit([name, var, bv(0)])
                for name in ("bvneg", "bvnot"):
                    yield emit([name, var]); yield emit([name, var], "simplify")
                for name in ("bvrol", "bvror"):
                    yield emit([name, var, 0]); yield emit([name, var, width+3])
                if width % 8 == 0: yield emit(["bswap", var])
                if width < 512:
                    for name in ("sx", "zx"): yield emit([name, 512-width, var])
                yield emit(["extract", width-1, 0, var], "simplify")
                yield emit(["eq", ["bvxor", var, bv(0x1234)], bv(0xdead)], "model")
                yield emit(["eq", var, bv(value)], "models")
                yield emit(["eq", var, bv(value)], "sat")
                yield emit(["land", ["eq", var, bv(value)], ["distinct", var, bv(value)]], "models")
                yield emit(["bvadd", var, bv(0)], "simplify")
                yield emit(["bvand", var, bv(0)], "simplify")
                yield emit(["reference", ["bvadd", var, bv(1)]])
                pred = ["eq", var, bv(value)]
                for name in ("iff", "lxor", "land", "lor"):
                    yield emit([name, pred, pred])
                yield emit(["lnot", pred]); yield emit(["ite", pred, var, bv(3)])
            for op in ("model", "models", "sat", "evaluate", "simplify"):
                for expr in (["null"], bv(0), ["eq", bv(1), bv(1)], ["eq", bv(0), bv(1)], ["string", "unbound"], ["assert", ["eq", var, bv(0)]], ["forall", var, ["eq", var, var]]):
                    yield dict(default, op=op, expr=expr)
            for op in ("selection", "lifecycle"):
                yield dict(default, op=op)
            for limit in (0, 1, 2, 4):
                yield dict(default, op="models", limit=limit, expr=["bvult", var, bv(3)])
            if width <= 256:
                yield dict(default, expr=["concat", var, ["var", 1]])
            for op in ("evaluate", "simplify", "model", "models", "sat"):
                array = ["array", width]
                stored = ["store", array, var, ["bv", "42", 8]]
                node = ["select", stored, var]
                expr = ["eq", node, ["bv", "42", 8]] if op in ("model", "models", "sat") else node
                yield dict(default, op=op, expr=expr)
                yield dict(default, op=op, expr=["let", "missing", bv(1), var])
        for arch in (0, 1, 2):
            yield dict(default, arch=arch, op="selection")


def main():
    """Write inputs and validate the original twice before any production edits."""
    import sys
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from solver import scenario
    cases = [{"fn": "scenario", "args": [json.dumps(r, separators=(",", ":"))]} for r in requests()]
    path = ROOT / "rust/solver-fixtures/inputs.jsonl"
    path.write_text("".join(json.dumps(r, separators=(",", ":")) + "\n" for r in cases), encoding="utf-8")
    first = [scenario(*r["args"]) for r in cases]
    second = [scenario(*r["args"]) for r in cases]
    differences = [i for i, (a,b) in enumerate(zip(first,second)) if a != b]
    receipt = dict(cases=len(cases), repeat_differences=differences,
                   errors=sorted(set(v for v in first if v.startswith('{"error":'))))
    (ROOT / "rust/solver-fixtures/native-preflight.json").write_text(json.dumps(receipt, indent=2)+"\n", encoding="utf-8")
    print(json.dumps(receipt, indent=2))
    if differences: raise SystemExit("Native observations are not repeatable")


if __name__ == "__main__":
    main()
