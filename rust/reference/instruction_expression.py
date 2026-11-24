"""Combine unchanged initial observations with supplemental native contract witnesses."""

import ctypes
from functools import cache
import importlib.util
import json
import os
from pathlib import Path

HERE = Path(__file__).resolve().parents[1] / "instruction-expression-planning"
_spec = importlib.util.spec_from_file_location("expression_initial", HERE / "adapter/instruction_expression.py")
_initial = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_initial)
INVALID = _initial.INVALID
ARCHES = ("arm32", "aarch64")
FAMILIES = ("custom-register", "volatile-node", "callback-metadata")
SHAPES = ((10, 2, 2), (4, 2, 2), (4, 2, 2))
_DLL = HERE / "native-build/supplement/Release/instruction_expression_supplement.dll"


@cache
def _observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_instruction_expression_supplement
    observe.argtypes = (ctypes.c_uint,) * 5
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return initial or supplemental native observations for a strictly validated request."""
    try:
        obj = json.loads(request)
        if not isinstance(obj, dict) or obj.keys() != {"arch", "family", "a", "b", "c"}:
            return INVALID
        if obj["family"] in _initial.FAMILIES:
            return _initial.scenario(request)
        arch = ARCHES.index(obj["arch"])
        family = FAMILIES.index(obj["family"])
        args = tuple(obj[key] for key in ("a", "b", "c"))
        if not all(type(value) is int and 0 <= value < limit for value, limit in zip(args, SHAPES[family])):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, family, *args).decode("utf-8")
