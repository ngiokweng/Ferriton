"""Observe native metadata without decoding any C++ string as Unicode."""

from functools import cache
import json
import os
from pathlib import Path
import sys


@cache
def _native():
    """Load the pinned runtime and length-aware C++ byte observer."""
    from aarch64_dataflow import _native as triton_native
    runtime = triton_native()
    folder = Path(__file__).resolve().parents[1] / "metadata-bytes-fixtures/native-build/Release"
    sys.path.insert(0, str(folder))
    handle = os.add_dll_directory(str(folder))
    import _metadata_bytes_oracle
    return _metadata_bytes_oracle, runtime, handle


def scenario(request: str) -> str:
    """Return a hex encoding of exact native bytes for one metadata fixture."""
    try:
        value = json.loads(request)
        if set(value) != {"bytes", "mode", "family"}:
            return '"invalid request"'
        if type(value["mode"]) is not int or not 0 <= value["mode"] <= 2:
            return '"invalid request"'
        if type(value["family"]) is not int or not 0 <= value["family"] <= 9:
            return '"invalid request"'
        text = value["bytes"]
        if not isinstance(text, str) or len(text) % 2 or any(c not in "0123456789abcdef" for c in text):
            return '"invalid request"'
        data = bytes.fromhex(text)
    except (ValueError, TypeError, KeyError):
        return '"invalid request"'
    result = _native()[0].observe(data, value["mode"], value["family"])
    return json.dumps({name: item.hex() for name, item in result.items()}, sort_keys=True, separators=(",", ":"))
