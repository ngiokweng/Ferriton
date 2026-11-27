"""Observe complete Triton decoder fields against the exact retained 5.0.7 oracle."""

import json

import aarch64
import arm32


def scenario(request: str) -> str:
    """Decode independent byte buffers on fresh CPUs, returning every field and error."""
    try:
        value = json.loads(request)
        if not isinstance(value, dict) or value.get("arch") not in ("aarch64", "arm32", "thumb"):
            return '"invalid request"'
        if not isinstance(value.get("buffers"), list):
            return '"invalid request"'
    except (ValueError, TypeError):
        return '"invalid request"'
    results = []
    for buffer in value["buffers"]:
        operations = [{"op": "decode", **buffer}]
        if value["arch"] == "thumb":
            operations.insert(0, {"op": "thumb", "value": True})
        encoded = json.dumps({"ops": operations}, separators=(",", ":"))
        output = (aarch64 if value["arch"] == "aarch64" else arm32).scenario(encoded)
        results.append(json.loads(output)[-1])
    return json.dumps(results, sort_keys=True, separators=(",", ":"))
