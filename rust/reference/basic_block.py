"""Observe native BasicBlock value operations through the pinned C++ library."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "thumb", "aarch64")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "basic-block-planning/native-build/Release/basic_block_oracle.dll"


@cache
def _observer():
    """Load pinned dependencies and return the five-argument native observer."""
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_basic_block
    observe.argtypes = (ctypes.c_uint,) * 5
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return defined-field snapshots for a strict fixture request, or an invalid result."""
    try:
        value = json.loads(request)
        fields = ("address", "size", "construction", "operation")
        if not isinstance(value, dict) or value.keys() != {"arch", *fields}:
            return INVALID
        arch = ARCHES.index(value["arch"])
        if any(type(value[key]) is not int for key in fields):
            return INVALID
        address, size, construction, operation = (value[key] for key in fields)
        if address not in range(6) or size not in range(7):
            return INVALID
        if construction not in (0, 1) or operation not in range(13):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, address, size, construction, operation).decode("utf-8")
