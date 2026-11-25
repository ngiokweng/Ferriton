"""Characterize Context in-place BasicBlock disassembly with the pinned native library."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "thumb", "aarch64", "unconfigured")
FIELDS = ("program", "address", "callback", "entry", "seed", "explicit")
LIMITS = (11, 6, 5, 3, 2, 2)
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "block-disassembly-planning/native-build/Release/block_disassembly_oracle.dll"


@cache
def _observer():
    """Return the loaded eight-argument native observer with pinned dependencies."""
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_block_disassembly
    observe.argtypes = (ctypes.c_uint,) * 8
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return complete native observations for a strict fixture request, or an invalid result."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", *FIELDS}:
            return INVALID
        arch = ARCHES.index(value["arch"])
        if any(type(value[key]) is not int or value[key] not in range(limit)
               for key, limit in zip(FIELDS, LIMITS)):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, *(value[key] for key in FIELDS), 0).decode("utf-8")
