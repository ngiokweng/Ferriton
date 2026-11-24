"""Observe native CPU clearing during callback traversal without replacing engines."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64", "unconfigured")
KINDS = ("memory_read", "register_read", "memory_write", "register_write", "symbolic")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "callback-architecture-clear-planning/native-build/Release/callback_architecture_clear_oracle.dll"


@cache
def _observer():
    """Load and retain the eight-unsigned-argument pinned native entry point."""
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_architecture_clear
    observe.argtypes = (ctypes.c_uint,) * 8
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return scoped-clear rows, projecting native-only exclusive probes from valid output."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", "kind", "failure", "clears", "position", "nesting", "thumb", "lea"}:
            return INVALID
        arch, kind = ARCHES.index(value["arch"]), KINDS.index(value["kind"])
        failure, clears, position, nesting, thumb, lea = (value[key] for key in
                                                       ("failure", "clears", "position", "nesting", "thumb", "lea"))
        if any(type(item) is not int for item in (failure, clears, position, nesting, thumb, lea)):
            return INVALID
        if failure not in range(3) or clears not in (1, 2) or position not in (0, 1) or nesting not in range(3):
            return INVALID
        if thumb not in (0, 1) or lea not in range(3) or (thumb and arch != 0):
            return INVALID
        if (failure == 2 and kind != 4) or (arch == 2 and kind != 4):
            return INVALID
        if lea and (kind != 0 or arch == 2 or nesting):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    result = json.loads(_observer()(arch, kind, failure, clears, position, nesting, thumb, lea).decode("utf-8"))
    # ArmContext has no tag observer; keep this probe in the frozen native evidence only.
    if isinstance(result, list):
        for row in result:
            if isinstance(row, dict):
                del row["exclusive"]
    return json.dumps(result, separators=(",", ":"))
