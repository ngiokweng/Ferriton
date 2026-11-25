"""Observe the pinned native memory-to-control-flow BasicBlock overload."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "thumb", "aarch64", "unconfigured")
FIELDS = ("program", "address", "callback", "entry")
LIMITS = (17, 5, 13, 3)
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "control-flow-disassembly-planning/native-build/Release/control_flow_disassembly_oracle.dll"


@cache
def _observer():
    """Return the six-integer observer function loaded with pinned adjacent dependencies."""
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_control_flow_disassembly
    observe.argtypes = (ctypes.c_uint,) * 6
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return complete ordered native observations, or the exact invalid-request string."""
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
