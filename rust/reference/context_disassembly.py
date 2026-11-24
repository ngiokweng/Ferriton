"""Observe in-place Context instruction decoding through the pinned native library."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "thumb", "aarch64", "unconfigured")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "context-disassembly-planning/native-build/Release/context_disassembly_oracle.dll"


@cache
def _observer():
    """Load pinned dependencies and return the six-unsigned-argument observer."""
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_context_disassembly
    observe.argtypes = (ctypes.c_uint,) * 6
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return complete ordered native snapshots for strict JSON, or the invalid result."""
    try:
        value = json.loads(request)
        fields = ("program", "address", "seed", "callback", "entry")
        if not isinstance(value, dict) or value.keys() != {"arch", *fields}:
            return INVALID
        arch = ARCHES.index(value["arch"])
        if any(type(value[key]) is not int for key in fields):
            return INVALID
        program, address, seed, callback, entry = (value[key] for key in fields)
        if not (0 <= program < 10 and 0 <= address < 5 and seed in (0, 1)):
            return INVALID
        if callback not in range(4) or entry not in (0, 1):
            return INVALID
        if arch == 3 and (callback or entry):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, program, address, seed, callback, entry).decode("utf-8")
