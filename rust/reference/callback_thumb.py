"""Observe real Thumb state inside native callbacks, including pending PC writes."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64", "unconfigured")
KINDS = ("memory_read", "register_read", "memory_write", "register_write", "symbolic")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "callback-thumb-planning/native-build/Release/callback_thumb_oracle.dll"


@cache
def _observer():
    """Load the pinned native observer; return its ten-unsigned-argument function."""
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_thumb
    observe.argtypes = (ctypes.c_uint,) * 10
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return ordered native observations for a strict request, or the invalid result."""
    try:
        value = json.loads(request)
        fields = ("initial", "target", "repeats", "position", "failure", "nesting", "odd", "lea")
        if not isinstance(value, dict) or value.keys() != {"arch", "kind", *fields}:
            return INVALID
        arch, kind = ARCHES.index(value["arch"]), KINDS.index(value["kind"])
        initial, target, repeats, position, failure, nesting, odd, lea = (value[key] for key in fields)
        if any(type(value[key]) is not int for key in fields):
            return INVALID
        if initial not in (0, 1) or target not in (0, 1) or repeats not in (1, 2) or position not in (0, 1):
            return INVALID
        if failure not in range(3) or nesting not in range(3) or odd not in (0, 1) or lea not in range(3):
            return INVALID
        if (failure == 2 and kind != 4) or (arch == 2 and kind != 4):
            return INVALID
        if lea and (kind != 0 or nesting or arch == 2):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, kind, initial, target, repeats, position, failure, nesting, odd, lea).decode("utf-8")
