"""Observe direct concrete callbacks on the pinned Triton Context."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

_DLL = Path(__file__).resolve().parents[1] / "context-callback-planning/native-build/Release/context_callback_oracle.dll"
ARCHES = ("arm32", "aarch64")
FAMILIES = ("ordering", "reentry", "error", "memory", "register", "lifecycle", "area-error", "memory-sync")
SIZES = (1, 2, 4, 8, 10, 16, 32, 64)
INVALID = '"invalid request"'


@cache
def _observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_context_callback
    observe.argtypes = (ctypes.c_uint,) * 5
    observe.restype = ctypes.c_char_p
    return observe


def _valid(family, a, b, c):
    if not all(type(x) is int for x in (a, b, c)):
        return False
    if family == "ordering":
        return 0 <= a < 4 and b in (0, 1) and c == 0
    if family == "reentry":
        return 0 <= a < 4 and 0 <= b < 4 and c in (0, 1) and (a != b or c == 0)
    if family == "error":
        return 0 <= a < 4 and 0 <= b < 4 and c == 0
    if family == "memory":
        return a in SIZES and b in (0, 1) and c in (0, 1)
    if family == "register":
        return a in (0, 1) and b == c == 0
    if family == "lifecycle":
        return 0 <= a < 5 and b == c == 0
    if family == "area-error":
        return 0 <= a < 3 and b in (0, 1) and c == 0
    return 0 <= a < 3 and b in (0, 1) and (c == 0 or a == 2 and c == 1)


def scenario(request: str) -> str:
    """Run one bounded native scenario and return its ordered observations."""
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
