"""Observe bounded instruction memory allocation against the pinned native library."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64")
OPERATIONS = ("direct", "wrapper")
TARGETS = ("byte", "word", "wide", "wrapping")
STORAGE = ("bitvector", "aligned", "array", "array_aligned")
MODES = ("plain", "replace", "wrong_width", "null_return", "symbolic_failure",
         "nested_volatile", "nested_memory", "dropped_nested", "metadata",
         "read_failure", "read_nested", "read_nested_failure", "write_failure",
         "write_nested", "write_mutation", "only_symbolized", "symbolic_store",
         "remove_owner", "extension", "array_width", "bad_lea", "narrow_input",
         "large_fit", "large_overflow")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "memory-allocation-planning/native-build/Release/memory_allocation_oracle.dll"


@cache
def _observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_memory_allocation
    observe.argtypes = (ctypes.c_uint,) * 9
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return trace JSON for a valid request, or the exact transport rejection."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", "operation", "target", "storage", "mode", "optimized", "prepopulate", "stage", "symbolic"}:
            return INVALID
        selectors = [table.index(value[key]) for key, table in
                     (("arch", ARCHES), ("operation", OPERATIONS), ("target", TARGETS),
                      ("storage", STORAGE), ("mode", MODES))]
        flags = [value[key] for key in ("optimized", "prepopulate", "stage", "symbolic")]
        if any(type(item) is not int or item not in range(5 if index == 2 else 2)
               for index, item in enumerate(flags)):
            return INVALID
        if selectors[2] == 2 and selectors[4] in (22, 23):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(*selectors, *flags).decode("utf-8")
