"""Characterize ARM LEA validity arithmetic through a pinned native observer."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "lea-register-validity-planning/native-build/Release/lea_register_validity_oracle.dll"


@cache
def _observer():
    """Return the seven-unsigned-argument native observer, loading its pinned dependencies."""
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_lea_register_validity
    observe.argtypes = (ctypes.c_uint,) * 7
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return complete ordered native rows for strict JSON input, or the invalid result."""
    try:
        value = json.loads(request)
        fields = ("shape", "entry", "flags", "address", "effect", "symbolic")
        if not isinstance(value, dict) or value.keys() != {"arch", *fields}:
            return INVALID
        arch = ARCHES.index(value["arch"])
        if any(type(value[key]) is not int for key in fields):
            return INVALID
        shape, entry, flags, address, effect, symbolic = (value[key] for key in fields)
        if not ((11 <= shape <= 24) and 0 <= entry < 6 and 0 <= flags < 8):
            return INVALID
        if address not in range(3) or effect not in range(6) or symbolic not in (0, 1):
            return INVALID
        if shape == 19 and entry >= 4 or shape not in (20, 21, 22, 23, 24) and symbolic:
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, shape, entry, flags, address, effect, symbolic).decode("utf-8")
