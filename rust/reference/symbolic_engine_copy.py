"""Native characterization of SymbolicEngine copy construction and assignment."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

_DLL = (
    Path(__file__).resolve().parents[1]
    / "symbolic-engine-copy-planning/native-build/Release/symbolic_engine_copy_oracle.dll"
)
_ARCHITECTURES = {"arm32": 0, "aarch64": 1}
_FIXTURES = {
    "copy-register": 0,
    "copy-byte-memory": 1,
    "copy-aligned-memory": 2,
    "copy-array-memory": 3,
    "copy-independent-ids": 4,
    "copy-owner-lifetime": 5,
    "assign-byte-state": 6,
    "assign-array-empty-destination": 7,
    "assign-array-populated-destination": 8,
    "assign-array-empty-source": 9,
    "assign-self": 10,
    "copy-path-state": 11,
    "assign-mode-context": 12,
    "assign-cross-architecture": 13,
    "copy-subregister": 14,
    "copy-expired-registry": 15,
}


@cache
def _load_observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observer = ctypes.CDLL(str(_DLL)).observe_symbolic_engine_copy
    observer.argtypes = (ctypes.c_uint, ctypes.c_uint)
    observer.restype = ctypes.c_char_p
    return observer


def scenario(request: str) -> str:
    """Return observations from fresh, callback-free native ARM engines."""
    try:
        data = json.loads(request)
        if not isinstance(data, dict) or set(data) != {"arch", "fixture"}:
            return '"invalid request"'
        architecture = _ARCHITECTURES[data["arch"]]
        fixture = _FIXTURES[data["fixture"]]
        if architecture == 0 and fixture == 14:
            return '"invalid request"'
    except (KeyError, TypeError, ValueError, RecursionError):
        return '"invalid request"'
    return _load_observer()(architecture, fixture).decode("utf-8")
