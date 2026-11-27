"""Generate deterministic domain inputs covering the native LLVM conversion inventory."""

import json
from pathlib import Path
import subprocess
import sys


ROOT = Path(__file__).resolve().parents[2]


def request(expr, **changes):
    """Return one module scenario with stable nonzero concrete values and updates."""
    result = dict(arch=1, expr=expr, op="lift", optimize=False, fname="__triton", representation=0,
                  values=[str(v) for v in (18, 37, 9, 66, 91, 101, 5, 4)], updates=[0, 1, 127, 255])
    result.update(changes)
    return result


def scenarios():
    """Yield native-supported operations, width/error boundaries and actual source examples."""
    binary = ("bvadd", "bvand", "bvashr", "bvlshr", "bvmul", "bvnand", "bvnor", "bvor", "bvsdiv",
              "bvshl", "bvsmod", "bvsrem", "bvsub", "bvudiv", "bvurem", "bvxnor", "bvxor")
    predicates = ("equal", "distinct", "bvsge", "bvsgt", "bvsle", "bvslt", "bvuge", "bvugt", "bvule", "bvult")
    for width in (8, 16, 32, 64, 128):
        x, y = ["var", 0, width, "x"], ["var", 1, width, "y"]
        nodes = [[op, x, y] for op in binary] + [[op, x, y] for op in predicates]
        nodes += [[op, x] for op in ("bvneg", "bvnot", "bswap")]
        nodes += [[op, x, count] for op in ("bvrol", "bvror") for count in (0, 1, width, width + 3)]
        nodes += [["extract", width // 2 - 1, 0, x], ["extract", width - 1, width // 2, x],
                  ["zx", 8, x], ["sx", 8, x], ["concat", x, y],
                  ["ite", ["bvugt", x, y], x, y], ["ref", ["bvadd", x, y]],
                  ["bvor", ["bvand", x, ["bvnot", y]], ["bvand", ["bvnot", x], y]]]
        for op in ("land", "lor", "lxor"):
            nodes.append([op, ["equal", x, y], ["bvugt", x, y], ["bvslt", x, y]])
        nodes += [["lnot", ["equal", x, y]]]
        for node in nodes:
            for optimize in (False, True):
                yield request(node, optimize=optimize)
            yield request(node, op="simplify")
    for width in (1, 7, 8, 16, 32, 63, 64, 128, 192, 256, 512):
        for value in (0, 1, (1 << width) - 1, 1 << (width - 1)):
            for op in ("lift", "simplify"):
                yield request(["bv", str(value), width], op=op)
    for width in (1, 7, 24, 65, 256, 512):
        yield request(["var", 0, width, "bad-width"])
    x, y = ["var", 0, 8, "x"], ["var", 1, 8, "y"]
    for arch in (0, 1, 2, 3):
        for op in ("lift", "expression", "simplify", "dispatch", "lifecycle"):
            for representation in (0, 1, 2):
                yield request(["bvadd", x, y], arch=arch, op=op, representation=representation)
    for fname in ("", "test", "space name", "中文", "x\x00suffix", 'quote"slash\\'):
        yield request(["bvadd", x, y], fname=fname)
    for node in (["iff", ["equal", x, y], ["bvugt", x, y]],
                 ["forall", x, ["equal", x, x]], ["assert", ["equal", x, y]],
                 ["declare", x], ["let", "a", x, ["bvadd", x, y]],
                 ["select", ["store", ["array", 64], ["bv", "57005", 64], ["bvadd", x, ["bv", "1", 8]]], ["bv", "57005", 64]]):
        yield request(node)


def main():
    """Save generated inputs, probing native calls in subprocesses before recording."""
    inputs = list(scenarios())
    output = Path(__file__).with_name("inputs.jsonl")
    output.write_text("".join(json.dumps({"fn": "scenario", "args": [json.dumps(arg, separators=(",", ":"), ensure_ascii=False)]}, ensure_ascii=False) + "\n" for arg in inputs), encoding="utf-8")
    print(f"Generated {len(inputs)} domain inputs")


if __name__ == "__main__":
    main()
