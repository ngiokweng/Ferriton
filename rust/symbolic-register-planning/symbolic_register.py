"""Call the pinned native SymbolicEngine register observation seam."""
import hashlib
import json
from pathlib import Path
import sys

_root = Path(__file__).resolve().parents[1]
_native = _root / "symbolic-register-planning/native-build/Release"
sys.path.insert(0, str(_native))
import _symbolic_register_oracle as _oracle

assert Path(_oracle.__file__).resolve().parent == _native.resolve()
_original = _root.parents[1] / "Triton/src/libtriton"
_fingerprints = {}
for _row in _oracle.source_fingerprints.strip("|").split("|"):
    _name, _sha = _row.split("=")
    assert hashlib.sha256((_original / _name).read_bytes()).hexdigest() == _sha, _name
    _fingerprints[_name] = _sha


def scenario(request: str) -> str:
    try:
        data = json.loads(request)
        if type(data) is not dict or type(data.get("ops")) is not list:
            return '"invalid request"'
        if len(data["ops"]) > 1000 or any(type(op) is not dict for op in data["ops"]):
            return '"invalid request"'
        return json.dumps(_oracle.scenario(data["ops"]), ensure_ascii=False,
                          sort_keys=True, separators=(",", ":"))
    except (ValueError, TypeError, KeyError, UnicodeError, OverflowError):
        return '"invalid request"'
