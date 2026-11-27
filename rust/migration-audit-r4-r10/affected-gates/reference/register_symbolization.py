"""Observe callback-aware register symbolization in the source-pinned native library."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64")
TARGETS = ("parent", "subregister", "byte", "flag", "immutable")
MODES = ("plain", "replace", "nested_volatile", "nested_symbolize", "symbolic_failure",
         "wrong_width", "null_return", "read_failure", "read_nested", "read_nested_failure",
         "variable_write_failure", "assignment_write_failure", "write_nested",
         "write_nested_failure", "variable_mutation", "assignment_ast_mutation",
         "preservation_read_failure", "preservation_read_nested", "preservation_read_nested_failure")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "register-symbolization-planning/native-build/Release/register_symbolization_oracle.dll"


@cache
def _observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_register_symbolization
    observe.argtypes = (ctypes.c_uint,) * 6
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return ordered native trace JSON for a bounded request, or a transport rejection."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", "target", "mode", "optimized", "prepopulate", "seed"}:
            return INVALID
        arch = ARCHES.index(value["arch"])
        target = TARGETS.index(value["target"])
        mode = MODES.index(value["mode"])
        flags = tuple(value[key] for key in ("optimized", "prepopulate", "seed"))
        if any(type(item) is not int or item not in (0, 1) for item in flags):
            return INVALID
        if arch == 0 and target == 4:
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, target, mode, *flags).decode("utf-8")
