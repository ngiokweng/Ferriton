"""Native callback exceptional exits and cross-architecture populated-array assignment."""

import ctypes
from contextlib import ExitStack
from functools import cache
import json
import os
from pathlib import Path


@cache
def _observer():
    """Load only the separately built observer of public pinned native APIs."""
    folder = Path(__file__).resolve().parents[1] / "lifetime-audit-fixtures/native-build/Release"
    python = folder.parents[2] / "context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
    with ExitStack() as directories:
        directories.enter_context(os.add_dll_directory(str(folder)))
        directories.enter_context(os.add_dll_directory(str(python)))
        call = ctypes.CDLL(str(folder / "lifetime_audit_oracle.dll")).observe_lifetime_audit
    call.argtypes = (ctypes.c_uint,) * 5
    call.restype = ctypes.c_char_p
    return call


def scenario(request: str) -> str:
    """Return exact native observations; invalid requests return a JSON string value."""
    try:
        values = json.loads(request)
        if not isinstance(values, list) or len(values) != 5:
            return '"invalid request"'
        if any(type(value) is not int or value < 0 for value in values):
            return '"invalid request"'
        domain, arch, kind, mutation, exit = values
        if domain > 1 or arch > 1 or mutation > 1 or exit > 1 or kind > (4 if domain == 0 else 7):
            return '"invalid request"'
        if domain == 0 and exit == 1 and kind != 4:
            return '"invalid request"'
    except (TypeError, ValueError, RecursionError):
        return '"invalid request"'
    return _observer()(*values).decode("utf-8")
