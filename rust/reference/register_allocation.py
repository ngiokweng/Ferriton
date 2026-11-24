"""Observe instruction register allocation against the source-pinned native library."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64")
OPERATIONS = ("direct", "wrapper")
TARGETS = ("parent", "subregister", "byte", "flag", "immutable")
MODES = ("plain", "replace", "nested_volatile", "nested_register", "symbolic_failure",
         "wrong_width", "metadata", "null_return", "read_failure", "write_failure",
         "dropped_nested", "write_nested", "write_ast_mutation", "read_nested", "read_nested_failure")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "register-allocation-planning/native-build/Release/register_allocation_oracle.dll"


@cache
def _observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_register_allocation
    observe.argtypes = (ctypes.c_uint,) * 6
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return native trace JSON for a bounded request, or a transport rejection."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", "operation", "target", "mode", "optimized", "prepopulate"}:
            return INVALID
        arch = ARCHES.index(value["arch"])
        operation = OPERATIONS.index(value["operation"])
        target = TARGETS.index(value["target"])
        mode = MODES.index(value["mode"])
        optimized, prepopulate = value["optimized"], value["prepopulate"]
        if any(type(item) is not int or item not in (0, 1) for item in (optimized, prepopulate)):
            return INVALID
        if arch == 0 and target == 4:
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, operation, target, mode, optimized, prepopulate).decode("utf-8")
