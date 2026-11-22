"""Numeric-only observations from the pinned native AST constant evaluator.

This seam does not observe graph identity, hash, depth, printers or modes.
"""
import hashlib
import json
import sys
from pathlib import Path

_root = Path(__file__).resolve().parents[1]
_native = _root / "oracle-native"
sys.path.insert(0, str(_native))
import triton

assert Path(triton.__file__).resolve().parent == _native.resolve()
_lock = json.loads((_root / "semantics-planning/numeric-oracle.json").read_text())
assert hashlib.sha256(Path(triton.__file__).read_bytes()).hexdigest() == _lock["module_sha256"]

_unary = ("bv", "bvneg", "bvnot")
_binary = ("bvadd", "bvsub", "bvmul", "bvand", "bvor", "bvxor", "bvnand",
           "bvnor", "bvxnor", "bvshl", "bvlshr", "bvashr", "bvudiv", "bvurem",
           "bvsdiv", "bvsrem", "bvsmod")


def scenario(request: str) -> str:
    """Validate transport first, then evaluate independent native constants."""
    try:
        ops = json.loads(request)["ops"]
        if not isinstance(ops, list):
            return '"invalid request"'
        for op in ops:
            name = op["op"]
            if name not in _unary + _binary:
                return '"invalid request"'
            for width in (op["width"], op.get("right_width", op["width"])):
                if type(width) is not int or not 0 <= width <= (1 << 32) - 1:
                    return '"invalid request"'
            for field in (("a", "b") if name in _binary else ("a",)):
                text = op[field]
                if (not isinstance(text, str) or not 0 < len(text) <= 155
                        or any(c not in "0123456789" for c in text)
                        or int(text) >= 1 << 512):
                    return '"invalid request"'
    except (ValueError, KeyError, TypeError, RecursionError):
        return '"invalid request"'
    ast = triton.TritonContext().getAstContext()
    results = []
    for op in ops:
        try:
            left = ast.bv(int(op["a"]), op["width"])
            name = op["op"]
            if name in _binary:
                right = ast.bv(int(op["b"]), op.get("right_width", op["width"]))
                node = getattr(ast, name)(left, right)
            else:
                node = left if name == "bv" else getattr(ast, name)(left)
            results.append({"value": str(node.evaluate()), "width": node.getBitvectorSize()})
        except TypeError as error:
            results.append({"error": "TypeError: " + str(error)})
    return json.dumps(results, sort_keys=True, separators=(",", ":"))
