"""Observe instruction-aware ARM AST reads in the source-pinned native library."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64")
FAMILIES = ("scalar", "memory", "implicit", "callbacks", "failure", "identity", "wrapping", "live-index")
SHAPES = ((6, 2, 4), (8, 5, 8), (8, 2, 2), (7, 4, 2), (7, 2, 1), (3, 2, 2), (3, 2, 2), (3, 2, 2))
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "native-build/Release/instruction_read_oracle.dll"


@cache
def _observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_instruction_read
    observe.argtypes = (ctypes.c_uint,) * 5
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return ordered native observations, or a stable response for invalid requests."""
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
