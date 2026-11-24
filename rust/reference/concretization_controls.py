"""Observe native ownership clears through a bounded, strict JSON verification transport."""

import ctypes
from functools import cache
import json
import os
from pathlib import Path

ARCHES = ("arm32", "aarch64", "unconfigured")
OPERATIONS = ("register", "registers", "memory")
TARGETS = ("parent", "alias", "other", "flag", "invalid", "foreign", "vector", "zero")
STORAGE = ("bitvector", "aligned", "array", "array_aligned")
RETENTION = ("none", "handles", "references")
TRIGGERS = ("direct", "register_read", "memory_read", "register_write", "symbolic")
INVALID = '"invalid request"'
_DLL = Path(__file__).resolve().parents[1] / "concretization-controls-planning/native-build/Release/concretization_controls_oracle.dll"


@cache
def _observer():
    with os.add_dll_directory(str(_DLL.parent)):
        observe = ctypes.CDLL(str(_DLL)).observe_concretization_controls
    observe.argtypes = (ctypes.c_uint,) * 7
    observe.restype = ctypes.c_char_p
    return observe


def scenario(request: str) -> str:
    """Return ordered native observations, or the exact malformed-request rejection."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.keys() != {"arch", "operation", "target", "storage", "retention", "trigger", "failure"}:
            return INVALID
        selectors = [table.index(value[key]) for key, table in
                     (("arch", ARCHES), ("operation", OPERATIONS), ("target", TARGETS),
                      ("storage", STORAGE), ("retention", RETENTION), ("trigger", TRIGGERS))]
        failure = value["failure"]
        if type(failure) is not int or failure not in (0, 1):
            return INVALID
        if value["operation"] != "register" and value["target"] != "parent":
            return INVALID
        if value["trigger"] == "direct" and failure:
            return INVALID
        if value["arch"] == "unconfigured" and any(selectors[2:] + [failure]):
            return INVALID
    except (TypeError, ValueError, RecursionError):
        return INVALID
    return _observer()(*selectors, failure).decode("utf-8")
