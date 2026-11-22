"""Characterization transport to the original native SymbolicVariable value type.

The native helper, not this adapter, constructs/copies/formats the original class.
Factory IDs, engine ownership and Python wrapper quirks are outside this unit.
"""

import json
import sys
from pathlib import Path

_root = Path(__file__).resolve().parents[1]
_native = _root / "oracle-native/cpu-probe-build/Release"
sys.path.insert(0, str(_native))
import _symbolic_variable_oracle as _oracle

assert Path(_oracle.__file__).resolve().parent == _native.resolve(), "exact-source symbolic variable oracle required"
_lock = json.loads((_root / "source-lock.json").read_text(encoding="utf-8"))
for _attribute, _source in (
    ("source_sha256", "src/libtriton/engines/symbolic/symbolicVariable.cpp"),
    ("header_sha256", "src/libtriton/includes/triton/symbolicVariable.hpp"),
    ("enums_sha256", "src/libtriton/includes/triton/symbolicEnums.hpp"),
    ("cpu_size_sha256", "src/libtriton/includes/triton/cpuSize.hpp"),
):
    assert getattr(_oracle, _attribute) == _lock[_source], _source


def scenario(request: str) -> str:
    """Validate transport, then observe every native operation and saved copy."""
    try:
        ops = json.loads(request)["ops"]
        if not isinstance(ops, list):
            return '"invalid request"'
        for op in ops:
            name = op["op"]
            if name in ("snapshot", "save", "restore", "self_assign", "reset"):
                continue
            if name == "new":
                for field, maximum in (("kind", 2), ("origin", (1 << 64) - 1),
                                       ("id", (1 << 64) - 1), ("size", (1 << 32) - 1)):
                    value = op[field]
                    if not isinstance(value, int) or isinstance(value, bool) or not 0 <= value <= maximum:
                        return '"invalid request"'
                value = op["alias"]
            elif name in ("alias", "comment"):
                value = op["value"]
            else:
                return '"invalid request"'
            if not isinstance(value, str):
                return '"invalid request"'
            value.encode("utf-8")
        return json.dumps(_oracle.scenario(ops), sort_keys=True, ensure_ascii=False, separators=(",", ":"))
    except (ValueError, KeyError, TypeError, UnicodeError):
        return '"invalid request"'
