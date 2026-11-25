"""Observe native field parsing/packing programs across ARM32, Thumb and AArch64."""

import json
from arm_field_arm32 import scenario as arm32
from arm_field_aarch64 import scenario as aarch64


def scenario(request: str) -> str:
    """Return exact native observations for a tagged request, or the invalid sentinel."""
    try:
        arg = json.loads(request)
        if not isinstance(arg, dict) or type(arg.get("arch")) is not int or arg["arch"] not in (0, 1):
            return '"invalid request"'
        arch = arg.pop("arch")
        return (arm32 if arch == 0 else aarch64)(json.dumps(arg, ensure_ascii=False, separators=(",", ":")))
    except (ValueError, TypeError, RecursionError):
        return '"invalid request"'
