"""Observe owning callback clear only after all native traversals have unwound."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64", "unconfigured")
KINDS = ("memory_read", "register_read", "memory_write", "register_write", "symbolic")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "callback-clear-planning/native-build/Release/callback_clear_oracle.dll"


@cache
def _observer():
    """Load and retain the six-unsigned-argument pinned native observer entry point."""
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_idle_clear
    observe.argtypes = (ctypes.c_uint,) * 6
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return complete idle-clear native rows or the exact malformed-request result."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", "kind", "failure", "copies", "clears", "mask"}:
            return INVALID
        arch, kind = ARCHES.index(value["arch"]), KINDS.index(value["kind"])
        failure, copies, clears, mask = (value[key] for key in ("failure", "copies", "clears", "mask"))
        if any(type(item) is not int for item in (failure, copies, clears, mask)):
            return INVALID
        if failure not in (0, 1, 2) or copies not in (1, 2) or clears not in (1, 2) or mask not in range(32):
            return INVALID
        if failure == 2 and kind != 4 or arch == 2 and kind != 4:
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, kind, failure, copies, clears, mask).decode("utf-8")
