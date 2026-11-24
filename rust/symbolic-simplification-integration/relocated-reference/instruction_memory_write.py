"""Observe instruction-associated memory expressions in pinned native Triton."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64")
FAMILIES = ("memory", "callback", "wrapper", "failure", "sequence")
SHAPES = ((8, 10, 6), (13, 3, 2), (4, 4, 2), (12, 2, 1), (4, 3, 2))
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "instruction-memory-write-planning/native-build/Release/instruction_memory_write_oracle.dll"


@cache
def _observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_instruction_memory_write
    observe.argtypes = (ctypes.c_uint,) * 5
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return ordered native observations for a bounded request, or an invalid response."""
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




