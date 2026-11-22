"""Observe native TaintEngine copy construction and dependency assignment on ARM."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

_DLL = Path(__file__).resolve().parents[1] / "taint-engine-copy-planning/native-build/Release/taint_engine_copy_oracle.dll"
_ARCHES = ("arm32", "aarch64")
_ACTIONS = ("copy", "assign", "assign-cross", "self-assign", "source-destroyed")
_GRAPHS = ("none", "bitvector", "aligned", "array")
_INVALID = '"invalid request"'


@cache
def _observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_taint_engine_copy
    observe.argtypes = (ctypes.c_uint,) * 5
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return a deterministic native observation for one bounded ownership fixture."""
    try:
        data = json.loads(request)
        if not isinstance(data, dict) or data.keys() != {"arch", "action", "graph", "seed", "wrapping"}:
            return _INVALID
        seed, wrapping = data["seed"], data["wrapping"]
        if type(seed) is not int or not 0 <= seed <= 3 or type(wrapping) is not bool:
            return _INVALID
        args = (_ARCHES.index(data["arch"]), _ACTIONS.index(data["action"]),
                _GRAPHS.index(data["graph"]), seed, wrapping)
    except (KeyError, TypeError, ValueError, RecursionError):
        return _INVALID
    return _observer()(*args).decode("utf-8")
