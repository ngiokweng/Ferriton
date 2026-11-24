"""Observe shared Context mode changes through a strict bounded JSON transport."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64", "unconfigured")
ACTIONS = ("enable", "disable", "clear")
TRIGGERS = ("direct", "memory_read", "register_read", "memory_write", "register_write", "symbolic")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "callback-mode-planning/native-build/Release/callback_mode_oracle.dll"


@cache
def _observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_callback_mode
    observe.argtypes = (ctypes.c_uint,) * 6
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return ordered native rows, or the exact malformed-request rejection."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", "action", "mode", "mask", "trigger", "failure"}:
            return INVALID
        arch, action, trigger = (table.index(value[key]) for key, table in
                                 (("arch", ARCHES), ("action", ACTIONS), ("trigger", TRIGGERS)))
        mode, mask, failure = (value[key] for key in ("mode", "mask", "failure"))
        if any(type(item) is not int for item in (mode, mask, failure)):
            return INVALID
        if not 0 <= mode < 12 or not 0 <= mask < 4096 or failure not in (0, 1):
            return INVALID
        if (action == 2 and mode != 0) or (trigger == 0 and failure):
            return INVALID
        if arch == 2 and trigger not in (0, 5):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, action, mode, mask, trigger, failure).decode("utf-8")
