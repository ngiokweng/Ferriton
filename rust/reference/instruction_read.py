"""Observe instruction-aware ARM AST reads through both frozen native fixtures."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64")
FAMILIES = ("scalar", "memory", "implicit", "callbacks", "failure", "identity", "wrapping", "live-index",
            "mixed-refresh", "prepopulated", "foreign-implicit", "refresh-failure")
SHAPES = ((6, 2, 4), (8, 5, 8), (8, 2, 2), (7, 4, 2), (7, 2, 1), (3, 2, 2), (3, 2, 2), (3, 2, 2),
          (3, 2, 2), (7, 2, 2), (4, 1, 2), (2, 2, 2))
INVALID = '"invalid request"'
_BUILD = Path(__file__).resolve().parents[1] / "instruction-read-planning/native-build"


@cache
def _observer(supplement):
    folder = _BUILD / ("supplement/Release" if supplement else "Release")
    name = "instruction_read_supplement.dll" if supplement else "instruction_read_oracle.dll"
    symbol = "observe_instruction_read_extra" if supplement else "observe_instruction_read"
    with os.add_dll_directory(str(folder)):
        observe = getattr(ctypes.CDLL(str(folder / name)), symbol)
    observe.argtypes = (ctypes.c_uint,) * 5
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return native observations for one bounded request, rejecting malformed JSON shapes."""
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
    return _observer(family >= 8)(arch, family - 8 if family >= 8 else family, *args).decode("utf-8")
