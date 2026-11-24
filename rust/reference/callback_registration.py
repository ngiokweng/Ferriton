"""Observe bounded callback registration through a strict JSON transport."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64", "unconfigured")
KINDS = ("memory_read", "register_read", "memory_write", "register_write", "symbolic")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "callback-registration-planning/native-build/Release/callback_registration_oracle.dll"


@cache
def _observer():
    """Load and retain the pinned observer's bounded registration entry point."""
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_callback_registration
    observe.argtypes = (ctypes.c_uint,) * 8
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return ordered native rows, or the exact malformed-request rejection."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", "outer", "target", "duplicate", "failure", "nested", "preexisting", "chain"}:
            return INVALID
        arch, outer, target = (table.index(value[key]) for key, table in
                               (("arch", ARCHES), ("outer", KINDS), ("target", KINDS)))
        flags = tuple(value[key] for key in ("duplicate", "failure", "nested", "preexisting"))
        if any(type(item) is not int or item not in (0, 1) for item in (flags[0], flags[2], flags[3])):
            return INVALID
        if type(flags[1]) is not int or flags[1] not in (0, 1, 2) or (flags[1] == 2 and outer != 4):
            return INVALID
        chain = value["chain"]
        if type(chain) is not int or chain not in (0, 1, 2):
            return INVALID
        if arch == 2 and (outer != 4 or (flags[2] and target != 4)):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, outer, target, *flags, chain).decode("utf-8")


@cache
def _lea_observer():
    """Load the append/read-operand witness from the same pinned observer DLL."""
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_registration_lea
    observe.argtypes = (ctypes.c_uint,) * 2
    observe.restype = ctypes.c_char_p
    return observe


def lea_scenario(request: str) -> str:
    """Observe appended mutable memory reads and callback/LEA-refresh failures."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", "failure"}:
            return INVALID
        arch = ARCHES[:2].index(value["arch"])
        failure = value["failure"]
        if type(failure) is not int or failure not in (0, 1, 2):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _lea_observer()(arch, failure).decode("utf-8")
