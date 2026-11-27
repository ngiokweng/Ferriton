"""Characterize native low-level AST graph APIs through the pinned C++ library."""

from functools import cache
import json
import os
from pathlib import Path
import sys


@cache
def _native():
    """Load the direct C++ observer with its matching native DLL."""
    from aarch64_dataflow import _native as triton_native
    runtime = triton_native()
    folder = Path(__file__).resolve().parents[1] / "ast-lowlevel-fixtures/native-build/Release"
    handle = os.add_dll_directory(str(folder))
    sys.path.insert(0, str(folder))
    import _ast_lowlevel_oracle
    return _ast_lowlevel_oracle, (handle, runtime)


def scenario(request: str) -> str:
    """Return exact native observations, or a transport error for malformed requests."""
    try:
        value = json.loads(request)
        if (type(value) is not dict or set(value) != {"case", "value", "width", "other"}
                or any(type(v) is not int or v < 0 or v > 4294967295 for v in value.values())
                or value["case"] > 8 or not 1 <= value["width"] <= 512
                or (value["case"] == 5 and value["other"] > 10000)):
            return '"invalid request"'
        observer, _ = _native()
        return observer.observe(value["case"], value["value"], value["width"], value["other"])
    except (ValueError, TypeError, OverflowError):
        return '"invalid request"'
