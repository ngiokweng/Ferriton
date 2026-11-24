"""Verification adapter for Triton's native memory expression removal."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

_DLL = (
    Path(__file__).resolve().parents[1]
    / "symbolic-memory-removal-planning/native-build/Release/memory_removal_oracle.dll"
)
_ARCHITECTURES = {"arm32": 0, "aarch64": 1}
_FIXTURES = {
    "single-byte": 0,
    "stale-owner": 1,
    "aligned-owner": 2,
    "array-owners": 3,
    "aligned-owner-in-array-mode": 4,
    "changed-origin": 5,
}


@cache
def _load_observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observer = ctypes.CDLL(str(_DLL)).observe_memory_removal
    observer.argtypes = (ctypes.c_uint, ctypes.c_uint, ctypes.c_uint64)
    observer.restype = ctypes.c_char_p
    return observer


def scenario(request: str) -> str:
    """Return exact native observations from one fresh ARM engine."""
    try:
        data = json.loads(request)
        if not isinstance(data, dict) or len(data) != 3:
            return '"invalid request"'
        arch = _ARCHITECTURES[data["arch"]]
        fixture = _FIXTURES[data["fixture"]]
        base = data["base"]
        # Array fixtures use a two-byte range addressable by both targets.
        limit = (1 << 32) - 1 if fixture in (3, 4) else 1 << 64
        if type(base) is not int or not 0 <= base < limit:
            return '"invalid request"'
    except (KeyError, TypeError, ValueError, RecursionError):
        return '"invalid request"'

    return _load_observer()(arch, fixture, base).decode("utf-8")
