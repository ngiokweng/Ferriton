"""Observe decorated ARM operand ASTs in the source-pinned native library."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64")
FAMILIES = ("shift", "extend", "vector", "priority", "immediate", "callbacks", "decoded", "boundary", "lea")
SHAPES = ((11, 13, 4), (8, 4, 26), (15, 6, 2), (3, 13, 2), (11, 4, 13), (3, 8, 2), (3, 1, 1), (8, 1, 1), (4, 2, 2))
WITNESSES = ("decoded-witness", "callback-witness", "mode-witness")
WITNESS_SHAPES = ((3, 1, 1), (2, 3, 2), (3, 8, 2))
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "operand-ast-planning/native-build/Release/operand_ast_oracle.dll"


@cache
def _observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_operand_ast
    observe.argtypes = (ctypes.c_uint,) * 5
    observe.restype = ctypes.c_char_p
    return observe


@cache
def _witness_observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL.with_name("operand_ast_witness_oracle.dll"))).observe_operand_ast_witness
    observe.argtypes = (ctypes.c_uint,) * 5
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return ordered native observations, or a stable response for invalid JSON requests."""
    try:
        obj = json.loads(request)
        if not isinstance(obj, dict) or obj.keys() != {"arch", "family", "a", "b", "c"}:
            return INVALID
        arch = ARCHES.index(obj["arch"])
        if obj["family"] in WITNESSES:
            args = tuple(obj[key] for key in ("a", "b", "c"))
            family = WITNESSES.index(obj["family"])
            if not all(type(value) is int and 0 <= value < limit for value, limit in zip(args, WITNESS_SHAPES[family])):
                return INVALID
            return _witness_observer()(arch, family, *args).decode("utf-8")
        family = FAMILIES.index(obj["family"])
        args = tuple(obj[key] for key in ("a", "b", "c"))
        if not all(type(value) is int and 0 <= value < limit for value, limit in zip(args, SHAPES[family])):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(arch, family, *args).decode("utf-8")
