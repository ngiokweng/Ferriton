"""Pinned native observations for the proposed bitvector transform family."""
import hashlib
import json
from pathlib import Path
import sys

_root = Path(__file__).resolve().parents[1]
_native = _root / "ast-transform-planning/native-build/Release"
sys.path.insert(0, str(_native))
import _ast_transform_oracle as _oracle

assert Path(_oracle.__file__).resolve().parent == _native.resolve()
assert hashlib.sha256((_native / "triton.dll").read_bytes()).hexdigest() == "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
_original = _root.parents[1] / "Triton/src/libtriton"
for _row in _oracle.source_fingerprints.strip("|").split("|"):
    _name, _sha = _row.split("=")
    assert hashlib.sha256((_original / _name).read_bytes()).hexdigest() == _sha, _name


def scenario(request: str) -> str:
    """Observe finite acyclic positive-width scalar graphs and native errors.

    Width-zero operands, arrays, cycles and malformed-arity printing are outside
    the domain. INTEGER remains available for internal payload slots. Native
    factory overloads, mode transformations and committed errors are preserved.
    """
    try:
        value = json.loads(request)
        if type(value) is not dict or type(value.get("ops")) is not list:
            return '"invalid request"'
        if len(value["ops"]) > 1000 or any(type(op) is not dict for op in value["ops"]):
            return '"invalid request"'
        return json.dumps(_oracle.scenario(value["ops"]), ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    except (ValueError, TypeError, KeyError, UnicodeError, OverflowError):
        return '"invalid request"'
