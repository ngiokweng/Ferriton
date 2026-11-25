"""Observe count-bounded memory decoding through the unchanged pinned native build."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "thumb", "aarch64", "unconfigured")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "memory-disassembly-planning/native-build/Release/memory_disassembly_oracle.dll"


@cache
def _observer():
    """Load pinned dependencies and return the six-unsigned-argument observer."""
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_memory_disassembly
    observe.argtypes = (ctypes.c_uint,) * 6
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return complete defined native fields for strict JSON, or an invalid result.

    Returned Instruction Thumb is uninitialized in native copy construction and
    is never read. CPU Thumb and all other instruction scalar fields are observed.
    """
    try:
        value = json.loads(request)
        fields = ("program", "address", "count", "callback", "entry")
        if not isinstance(value, dict) or value.keys() != {"arch", *fields}:
            return INVALID
        arch = ARCHES.index(value["arch"])
        if any(type(value[key]) is not int for key in fields):
            return INVALID
        program, address, count, callback, entry = (value[key] for key in fields)
        if not (0 <= program < 12 and 0 <= address < 5 and 0 <= count < 4):
            return INVALID
        if not (0 <= callback < 12 and 0 <= entry < 3):
            return INVALID
        if arch == 3 and (callback or entry):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, program, address, count, callback, entry).decode("utf-8")
