"""Differential adapter for Triton's native register expression removal."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

_DLL = (
    Path(__file__).resolve().parents[1]
    / "symbolic-register-removal-planning/native-build/Release/register_removal_oracle.dll"
)
_ARCHITECTURES = {"arm32": 0, "aarch64": 1}
_FIXTURES = {
    "single-register": 0,
    "replacement-owner": 1,
    "changed-origin": 2,
    "unassigned-volatile": 3,
    "repeat-removal": 4,
    "subregister-view": 5,
    "foreign-engine-owner": 6,
}


@cache
def _load_observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observer = ctypes.CDLL(str(_DLL)).observe_register_removal
    observer.argtypes = (ctypes.c_uint, ctypes.c_uint)
    observer.restype = ctypes.c_char_p
    return observer


def scenario(request: str) -> str:
    """Return exact native observations from one fresh ARM engine."""
    try:
        data = json.loads(request)
        if not isinstance(data, dict) or len(data) != 2:
            return '"invalid request"'
        architecture = _ARCHITECTURES[data["arch"]]
        fixture = _FIXTURES[data["fixture"]]
        if architecture == 0 and fixture == 5:
            return '"invalid request"'
    except (KeyError, TypeError, ValueError, RecursionError):
        return '"invalid request"'

    return _load_observer()(architecture, fixture).decode("utf-8")
