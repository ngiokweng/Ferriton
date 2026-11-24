"""Observe direct solver-free simplification in the source-pinned native library."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64")
FAMILIES = ("walk", "failure", "nested", "management", "boundary")
SHAPES = ((13, 6, 2), (3, 4, 2), (2, 2, 1), (3, 2, 1), (10, 1, 1))
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "symbolic-simplification-planning/native-build/Release/symbolic_simplification_oracle.dll"


@cache
def _observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_symbolic_simplification
    observe.argtypes = (ctypes.c_uint,) * 5
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return native observation rows for one bounded request, or reject its transport."""
    try:
        obj = json.loads(request)
        if not isinstance(obj, dict) or obj.keys() != {"arch", "family", "a", "b", "c"}:
            return INVALID
        arch = ARCHES.index(obj["arch"])
        family = FAMILIES.index(obj["family"])
        args = tuple(obj[key] for key in ("a", "b", "c"))
        if not all(type(value) is int and 0 <= value < limit for value, limit in zip(args, SHAPES[family])):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, family, *args).decode("utf-8")
