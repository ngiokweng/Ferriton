"""Observe automatic symbolic-expression allocation against the pinned native library."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64")
OPERATIONS = ("direct", "instruction")
MODES = ("plain", "nested", "reserved", "failure", "zero_extend", "sign_extend", "null", "missing_engine", "metadata")
_DLL = Path(__file__).resolve().parents[1] / "symbolic-allocation-planning/native-build/Release/symbolic_allocation_oracle.dll"
INVALID = '"invalid request"'


@cache
def _observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_symbolic_allocation
    observe.argtypes = (ctypes.c_uint,) * 4
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return native allocation observations or reject invalid transport data."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", "operation", "mode", "prepopulate"}:
            return INVALID
        arch = ARCHES.index(value["arch"])
        operation = OPERATIONS.index(value["operation"])
        mode = MODES.index(value["mode"])
        prepopulate = value["prepopulate"]
        if type(prepopulate) is not int or prepopulate not in (0, 1):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, operation, mode, prepopulate).decode("utf-8")
