"""Observe pinned native NOP/common IR behavior through a finite JSON request domain."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "thumb", "aarch64", "unconfigured")
FIELDS = ("entry", "modes", "seed", "address", "callback", "shape")
LIMITS = (3, 8, 8, 5, 8, 8)
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "ir-nop-planning/native-build/Release/ir_nop_oracle.dll"


@cache
def _observer():
    """Return the typed eight-integer observer from the adjacent pinned DLLs."""
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_ir_nop
    observe.argtypes = (ctypes.c_uint,) * 8
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return complete ordered observations or the exact invalid-request JSON string."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", *FIELDS}:
            return INVALID
        arch = ARCHES.index(value["arch"])
        if any(type(value[key]) is not int or value[key] not in range(limit)
               for key, limit in zip(FIELDS, LIMITS)):
            return INVALID
        if (value["shape"] in (1, 7) and value["entry"] != 0) or (value["shape"] in range(2, 7) and value["entry"] == 0):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, *(value[key] for key in FIELDS), 0).decode("utf-8")
