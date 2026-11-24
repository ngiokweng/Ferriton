"""Observe defined callback erasures through a strict JSON verification transport."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64", "unconfigured")
KINDS = ("memory_read", "register_read", "memory_write", "register_write", "symbolic")
POSITIONS = ("before", "after", "duplicate", "missing", "same_id")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "callback-removal-planning/native-build/Release/callback_removal_oracle.dll"


@cache
def _observer(name, arguments):
    """Load and retain a typed entry point from this checkpoint's pinned observer."""
    with os.add_dll_directory(str(_DLL.parent)):
        observe = getattr(ctypes.CDLL(str(_DLL)), name)
    observe.argtypes = (ctypes.c_uint,) * arguments
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return complete native removal rows, or the exact malformed-request result."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", "outer", "target", "position", "nested", "failure", "append", "caught"}:
            return INVALID
        arch, outer, target, position = (table.index(value[key]) for key, table in
            (("arch", ARCHES), ("outer", KINDS), ("target", KINDS), ("position", POSITIONS)))
        nested, failure, append, caught = (value[key] for key in ("nested", "failure", "append", "caught"))
        if any(type(item) is not int for item in (nested, failure, append, caught)):
            return INVALID
        if nested not in (0, 1, 2) or failure not in (0, 1, 2) or append not in (0, 1) or caught not in (0, 1):
            return INVALID
        if nested == 2 and outer == target:
            return INVALID
        if failure == 2 and (target if nested == 2 else outer) != 4:
            return INVALID
        if arch == 2 and (outer != 4 or nested == 2):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer("observe_callback_removal", 8)(arch, outer, target, position, nested, failure, append, caught).decode("utf-8")


def lea_scenario(request: str) -> str:
    """Observe erasure before/after a live memory callback, including its LEA refresh."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", "position", "refresh", "failure", "append"}:
            return INVALID
        arch = ARCHES[:2].index(value["arch"])
        position = POSITIONS[:2].index(value["position"])
        refresh, failure, append = (value[key] for key in ("refresh", "failure", "append"))
        if any(type(item) is not int for item in (refresh, failure, append)):
            return INVALID
        if refresh not in (0, 1) or failure not in (0, 1, 2) or append not in (0, 1):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer("observe_removal_lea", 5)(arch, position, refresh, failure, append).decode("utf-8")
