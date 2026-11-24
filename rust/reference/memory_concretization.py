"""Observe bounded explicit and automatic memory concretization in the native library."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64")
OPERATIONS = ("address", "access", "write_byte", "write_access", "write_vector", "write_pointer")
TARGETS = ("byte", "word", "wide", "wrapping", "empty")
STORAGE = ("bitvector", "aligned", "array", "array_aligned")
MODES = ("plain", "scalar", "array_width", "null_return", "symbolic_failure",
         "nested_retained", "nested_dropped", "nested_concretize", "clear",
         "read_failure", "read_operand", "read_nested", "write_failure",
         "write_nested", "extension", "later_byte", "only_symbolized", "read_lea",
         "read_lea_failure", "nested_failure")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "memory-concretization-planning/native-build/Release/memory_concretization_oracle.dll"


@cache
def _observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_memory_concretization
    observe.argtypes = (ctypes.c_uint,) * 9
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return ordered native trace JSON, or the exact transport rejection."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", "operation", "target", "storage", "mode", "optimized", "prepopulate", "stage", "enabled"}:
            return INVALID
        selectors = [table.index(value[key]) for key, table in
                     (("arch", ARCHES), ("operation", OPERATIONS), ("target", TARGETS),
                      ("storage", STORAGE), ("mode", MODES))]
        flags = [value[key] for key in ("optimized", "prepopulate", "stage", "enabled")]
        if any(type(item) is not int or item not in range(3 if index == 2 else 2)
               for index, item in enumerate(flags)):
            return INVALID
        if selectors[2] == 4 and selectors[1] not in (4, 5):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(*selectors, *flags).decode("utf-8")
