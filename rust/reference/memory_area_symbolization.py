"""Observe the pinned native memory-area overload through a bounded JSON transport."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64", "unconfigured")
LENGTHS = ("empty", "byte", "three", "eight", "sixty_five")
MODES = ("plain", "read_failure", "write_failure", "symbolic_failure", "replace",
         "wrong_width", "null_return", "nested_read", "nested_write", "nested_symbolic",
         "read_retarget", "read_expand", "write_mutation")
STORAGE = ("bitvector", "aligned", "array", "array_aligned")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "memory-area-symbolization-planning/native-build/Release/memory_area_symbolization_oracle.dll"


@cache
def _observer():
    """Load the isolated DLL, returning its typed eight-integer observation entry point."""
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_memory_area_symbolization
    observe.argtypes = (ctypes.c_uint,) * 8
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return exact ordered native JSON for a bounded request, or a transport rejection."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", "length", "mode", "storage", "optimized", "prepopulate", "position", "wrapping"}:
            return INVALID
        arch, length = ARCHES.index(value["arch"]), LENGTHS.index(value["length"])
        mode, storage = MODES.index(value["mode"]), STORAGE.index(value["storage"])
        flags = tuple(value[key] for key in ("optimized", "prepopulate", "position", "wrapping"))
        if any(type(flag) is not int or flag not in (0, 1) for flag in (flags[0], flags[1], flags[3])):
            return INVALID
        if type(flags[2]) is not int or flags[2] not in (0, 1, 2):
            return INVALID
        if arch == 2 and (length > 1 or mode or storage or any(flags)):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, length, mode, storage, *flags).decode("utf-8")
