"""Construct source-derived Synthesis requests and original-test expression witnesses."""

import importlib.util
import itertools
import json
from pathlib import Path
import sys


ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "rust/reference"))
from synthesis import _native, scenario


def request(expr, **changes):
    """Return one bounded scenario, accepting explicit overrides for feature/graph cases."""
    result = dict(arch=1, expr=expr, flags=[False, False, False], representation=0,
                  values=[str(v) for v in (18, 37, 9, 255, 0, 1, 127, 128)],
                  updates=[0, 1, 127, 255], optimize=False, solver="default")
    result.update(changes)
    return result


def original_expressions(t):
    """Translate the original AST-only test inputs without rewriting their expressions."""
    path = ROOT / "rust/oracle-native/triton-pinned/src/testers/unittests/test_synthesizer.py"
    spec = importlib.util.spec_from_file_location("synthesis_original_tests", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    fixture = module.TestSynth_1()
    fixture.setUp()
    names = {getattr(t.AST_NODE, name): name.lower() for name in dir(t.AST_NODE) if name.isupper()}
    def convert(node):
        """Preserve original operator/child order, widths, values and variable aliases."""
        kind = node.getType()
        if kind == t.AST_NODE.VARIABLE:
            var = node.getSymbolicVariable()
            return ["var", var.getId(), var.getBitSize(), var.getAlias()]
        if kind == t.AST_NODE.BV:
            return ["bv", str(node.evaluate()), node.getBitvectorSize()]
        children = node.getChildren()
        name = names[kind]
        if name in ("zx", "sx"):
            return [name, int(str(children[0])), convert(children[1])]
        if name == "extract":
            return [name, int(str(children[0])), int(str(children[1])), convert(children[2])]
        return [name, *[convert(child) for child in children]]
    return [(expected, convert(node)) for expected, node in fixture.obf_exprs]


def main():
    """Save generated/domain requests and prove original AST-only assertions on ARM."""
    t, _ = _native()
    cases = []
    def add(expr, **options):
        cases.append(request(expr, **options))
    binary = ("bvadd", "bvand", "bvmul", "bvnand", "bvnor", "bvor", "bvrol", "bvror",
              "bvsdiv", "bvsmod", "bvsrem", "bvsub", "bvudiv", "bvurem", "bvxnor", "bvxor")
    for width, arch, representation in itertools.product((8, 16, 32, 64), (1, 2), (0, 1, 2)):
        x, y = ["var", 0, width, "x"], ["var", 1, width, "y"]
        expanded = ["bvadd", x, ["bv", "0", width]]
        for op in ("bvneg", "bvnot", "bswap"):
            add([op, expanded], arch=arch, representation=representation)
        for op in binary:
            add([op, expanded, y], arch=arch, representation=representation)
    x, y, z = (["var", i, 8, alias] for i, alias in enumerate(("x", "y", "z")))
    xor = ["bvor", ["bvand", x, ["bvnot", y]], ["bvand", ["bvnot", x], y]]
    zero = ["bvadd", ["bvsub", ["bvor", x, y], ["bvadd", x, y]], ["bvand", x, y]]
    shapes = [["bvneg", ["bvnot", x]], xor, zero, ["bvadd", xor, z],
              ["ref", ["bvadd", xor, z]], ["bvadd", ["shared", "s", xor], ["shared", "s", xor]],
              ["bv", "42", 8], x, ["zx", 8, xor], ["extract", 3, 0, xor],
              ["bvadd", ["bvneg", ["bvnot", x]], ["bvneg", ["bvnot", y]]]]
    for expr, flags, arch in itertools.product(shapes, itertools.product((False, True), repeat=3), (1, 2, 3)):
        add(expr, flags=list(flags), arch=arch)
    for width in (1, 7, 24, 65, 128, 256, 512):
        var = ["var", 0, width, "wide"]
        add(["bvneg", ["bvadd", var, ["bv", "0", width]]], flags=[True, True, False])
        add(["bvxor", var, var], flags=[False, False, True])
    add(["bvadd", ["zx", 8, x], ["var", 1, 16, "wide_y"]], flags=[True, False, False])
    for const in (0, 1, 37, 92, 128, 255):
        for op in ("bvadd", "bvand", "bvmul", "bvsub", "bvxor"):
            add([op, ["bvadd", x, ["bv", "0", 8]], ["bv", str(const), 8]], flags=[True, False, False])
    for expr in (xor, zero, ["bvneg", ["bvnot", x]]):
        add(expr, flags=[True, True, True], solver="bitwuzla")
        add(expr, flags=[True, True, True], optimize=True)
    add(["bv", "1", 8], arch=0)
    add(["string", "metadata"], flags=[False, True, False])
    add(["integer", "1"])
    originals = []
    for expected, expr in original_expressions(t):
        arg = request(expr, flags=[True, True, True], representation=1)
        result = json.loads(scenario(json.dumps(arg)))
        assert result["output"]["text"] == expected, (expected, result)
        originals.append(dict(expected=expected, request=arg))
        cases.append(arg)
    folder = Path(__file__).resolve().parent
    (folder / "inputs.jsonl").write_text("".join(json.dumps({"fn": "scenario", "args": [json.dumps(arg, separators=(',', ':'))]}) + "\n" for arg in cases))
    (folder / "original-expressions.json").write_text(json.dumps(originals, indent=2) + "\n")
    print(f"Prepared {len(cases)} domain cases; {len(originals)} unchanged original expression assertions pass on ARM")


if __name__ == "__main__":
    main()
