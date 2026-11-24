"""Observe direct memory symbolization using the source-pinned native library."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64")
TARGETS = ("byte", "word", "dword", "wide")
STORAGE = ("bitvector", "aligned", "array", "array_aligned")
MODES = ("plain", "replace", "nested_volatile", "nested_symbolize", "symbolic_failure",
         "wrong_width", "null_return", "read_failure", "read_nested", "read_nested_failure",
         "write_failure", "write_nested", "write_nested_failure", "variable_mutation",
         "read_retarget", "read_shrink", "read_grow", "late_failure")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "memory-symbolization-planning/native-build/Release/memory_symbolization_oracle.dll"


@cache
def _observer():
    """Load the observer with its pinned dependencies from the local build directory."""
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_memory_symbolization
    observe.argtypes = (ctypes.c_uint,) * 7
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return ordered native JSON for a bounded request, or an exact transport rejection."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", "target", "mode", "storage", "optimized", "prepopulate", "address"}:
            return INVALID
        arch = ARCHES.index(value["arch"])
        target = TARGETS.index(value["target"])
        mode = MODES.index(value["mode"])
        storage = STORAGE.index(value["storage"])
        flags = tuple(value[key] for key in ("optimized", "prepopulate", "address"))
        if any(type(item) is not int or item not in (0, 1) for item in flags):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, target, mode, storage, *flags).decode("utf-8")
