"""Observe defined native vector editing and local effect-address comparator behavior."""

from functools import cache
import json
import os
from pathlib import Path
import sys


@cache
def _native():
    """Load the pinned direct C++ value-container observer and retain DLL ownership."""
    from aarch64_dataflow import _native as triton_native
    runtime = triton_native()
    folder = Path(__file__).resolve().parents[1] / "value-container-fixtures/native-build/Release"
    handle = os.add_dll_directory(str(folder))
    sys.path.insert(0, str(folder))
    import _value_container_oracle
    return _value_container_oracle, (handle, runtime)


def scenario(request: str) -> str:
    """Return observations from defined initialized slots, or reject malformed transport."""
    try:
        value = json.loads(request)
        if (type(value) is not dict or set(value) != {"case", "position", "end", "base"}
                or any(type(v) is not int or v < 0 for v in value.values())
                or value["case"] > 4 or value["position"] > 3 or value["end"] > 6
                or value["base"] > 18446744073709551615
                or (value["case"] == 0 and value["position"] == 3)
                or (value["case"] == 2 and not value["position"] <= value["end"] <= 3)):
            return '"invalid request"'
        observer, _ = _native()
        return observer.observe(value["case"], value["position"], value["end"], value["base"])
    except (ValueError, TypeError, OverflowError):
        return '"invalid request"'
