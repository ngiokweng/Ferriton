"""Observe native SymbolicEngine memory-area overloads on both ARM CPUs."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

_DLL = Path(__file__).resolve().parents[1] / "symbolic-memory-area-planning/native-build/Release/symbolic_memory_area_oracle.dll"
_ARCHITECTURES = {"arm32": 0, "aarch64": 1}
_MODES = {"bitvector": 0, "aligned": 1, "array": 2, "array-aligned": 3, "array-optimized": 4}
_FIXTURES = {
    "read": 0, "symbolize": 1, "resymbolize": 2, "sparse": 3,
    "concretize-byte-flags": 4, "concretize-access-flags": 5,
    "empty": 6, "mode-transition": 7,
}


@cache
def _load_observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observer = ctypes.CDLL(str(_DLL)).observe_symbolic_memory_area
    observer.argtypes = (ctypes.c_uint, ctypes.c_uint, ctypes.c_uint, ctypes.c_uint64, ctypes.c_size_t)
    observer.restype = ctypes.c_char_p
    return observer


def scenario(request: str) -> str:
    """Return deterministic observations; fixture sizes are bounded to 129 bytes."""
    try:
        data = json.loads(request)
        if not isinstance(data, dict) or set(data) != {"arch", "mode", "fixture", "base", "size"}:
            return '"invalid request"'
        arch = _ARCHITECTURES[data["arch"]]
        mode = _MODES[data["mode"]]
        fixture = _FIXTURES[data["fixture"]]
        base, size = data["base"], data["size"]
        if type(base) is not int or not 0 <= base < 1 << 64:
            return '"invalid request"'
        if type(size) is not int or not 0 <= size <= 129:
            return '"invalid request"'
        if fixture == 3 and size != 5 or fixture == 4 and size != 3 or fixture == 5 and size != 2:
            return '"invalid request"'
        if fixture == 6 and size != 0 or fixture == 7 and size != 3:
            return '"invalid request"'
    except (KeyError, TypeError, ValueError, RecursionError):
        return '"invalid request"'
    return _load_observer()(arch, mode, fixture, base, size).decode("utf-8")
