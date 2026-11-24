"""Observe Context LEA initialization and callback refresh in pinned native Triton."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64")
FAMILIES = ("init", "refresh", "failure", "symbolic", "boundary", "read-order")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "context-lea-planning/native-build/Release/context_lea_oracle.dll"


@cache
def _observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_context_lea
    observe.argtypes = (ctypes.c_uint,) * 5
    observe.restype = ctypes.c_char_p
    return observe


def _valid(family, a, b, c):
    if not all(type(value) is int for value in (a, b, c)):
        return False
    if family == "init":
        return 0 <= a < 4 and 0 <= b < 3 and 0 <= c < 4
    if family == "refresh":
        return 0 <= a < 3 and b in (0, 1) and 0 <= c < 4
    if family == "failure":
        return a in (0, 1) and b in (0, 1) and c in (0, 1)
    if family == "symbolic":
        return a in (0, 1) and b in (0, 1) and c in (0, 1)
    if family == "read-order":
        return 0 <= a < 3 and b in (0, 1) and c in (0, 1)
    return 0 <= a < 4 and b in (0, 1) and c == 0


def scenario(request: str) -> str:
    """Return ordered native observations for one validated JSON scenario."""
    try:
        obj = json.loads(request)
        if not isinstance(obj, dict) or obj.keys() != {"arch", "family", "a", "b", "c"}:
            return INVALID
        family = obj["family"]
        args = obj["a"], obj["b"], obj["c"]
        arch, index = ARCHES.index(obj["arch"]), FAMILIES.index(family)
        if not _valid(family, *args):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, index, *args).decode("utf-8")
