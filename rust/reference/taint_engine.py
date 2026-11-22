"""Observe callback-free Triton taint operations on ARM32 and AArch64."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

_DLL = Path(__file__).resolve().parents[1] / "taint-engine-planning/native-build/Release/taint_engine_oracle.dll"
_ARCH = ("arm32", "aarch64")
_FIELDS = ("base", "index", "segment")
_OPERATIONS = ("mem-imm", "mem-mem", "mem-reg", "reg-imm", "reg-mem", "reg-reg")
_POINTERS = ("off", "enabled", "source", "destination", "both")
_LAYOUTS = ("disjoint", "narrow-source", "narrow-destination", "forward", "backward",
            "wrapped-address", "empty-source", "empty-destination")
_GRAPHS = ("none", "bitvector", "aligned", "array")
_INVALID = '"invalid request"'


@cache
def _observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observer = ctypes.CDLL(str(_DLL)).observe_taint_engine
    observer.argtypes = (ctypes.c_uint,) * 8
    observer.restype = ctypes.c_char_p
    return observer


def scenario(request: str) -> str:
    """Return the native observation for a storage, pointer or propagation fixture."""
    try:
        data = json.loads(request)
        if not isinstance(data, dict):
            return _INVALID
        arch = _ARCH.index(data["arch"])
        kind = data["kind"]
        if kind == "storage" and data.keys() == {"arch", "kind"}:
            args = (arch, 0, 0, 0, 0, 0, 0, 0)
        elif kind == "pointer" and data.keys() == {"arch", "kind", "field", "empty"}:
            if type(data["empty"]) is not bool:
                return _INVALID
            args = (arch, 1, _FIELDS.index(data["field"]), data["empty"], 0, 0, 0, 0)
        elif kind == "direct" and data.keys() == {"arch", "kind", "target", "flag", "graph"}:
            flag = data["flag"]
            if type(flag) is not bool:
                return _INVALID
            pair = ("memory", "register").index(data["target"]) * 3
            args = (arch, 3, pair + flag * 6, 0 if flag else 2, 0, 0,
                    _GRAPHS.index(data["graph"]), 0)
        elif kind == "propagation" and data.keys() == {
            "arch", "kind", "operation", "pair", "seeds", "pointer", "layout", "graph", "wrapped"
        }:
            seeds, wrapped = data["seeds"], data["wrapped"]
            if type(seeds) is not int or not 0 <= seeds <= 3 or type(wrapped) is not bool:
                return _INVALID
            operation = ("assign", "union").index(data["operation"]) * 6 + _OPERATIONS.index(data["pair"])
            args = (arch, 2, operation, seeds, _POINTERS.index(data["pointer"]),
                    _LAYOUTS.index(data["layout"]), _GRAPHS.index(data["graph"]), wrapped)
        else:
            return _INVALID
    except (KeyError, TypeError, ValueError, RecursionError):
        return _INVALID
    return _observer()(*args).decode("utf-8")
