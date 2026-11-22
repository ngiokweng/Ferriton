"""Characterization transport to the pinned native ArmOperandProperties class."""
import json
import sys
from pathlib import Path

_root = Path(__file__).resolve().parents[1]
_native = _root / "oracle-native/cpu-probe-build/Release"
sys.path.insert(0, str(_native))
import _arm_operand_oracle as _oracle

assert Path(_oracle.__file__).parent == _native, "exact-source operand oracle required"
_lock = json.loads((_root / "source-lock.json").read_text(encoding="utf-8"))
assert _oracle.source_sha256 == _lock["src/libtriton/arch/arm/armOperandProperties.cpp"]
assert _oracle.header_sha256 == _lock["src/libtriton/includes/triton/armOperandProperties.hpp"]
assert _oracle.enums_sha256 == _lock["src/libtriton/includes/triton/archEnums.hpp"]


def scenario(request: str) -> str:
    """Run property operations on a fresh original object, retaining state on errors."""
    try:
        ops = json.loads(request)["ops"]
        if not isinstance(ops, list):
            return '"invalid request"'
        commands = []
        for op in ops:
            name = op["op"]
            if name in ("snapshot", "save", "restore", "reset"):
                commands.append(name)
                continue
            value = op["value"]
            if name == "subtracted":
                if not isinstance(value, bool):
                    return '"invalid request"'
                value = int(value)
            elif not isinstance(value, int) or isinstance(value, bool):
                return '"invalid request"'
            elif name == "vector_index":
                if not -(1 << 31) <= value < (1 << 31):
                    return '"invalid request"'
            elif name in ("shift_type", "extend_type", "vas_type"):
                if not 0 <= value <= 15:
                    return '"invalid request"'
            elif name == "shift_register":
                if not 0 <= value <= 1305:
                    return '"invalid request"'
            elif name in ("shift_immediate", "extended_size"):
                if not 0 <= value < (1 << 32):
                    return '"invalid request"'
            else:
                return '"invalid request"'
            commands.append(f"{name} {value}")
        result = _oracle.scenario(";".join(commands))
        return json.dumps(json.loads(result), sort_keys=True, separators=(",", ":"))
    except (ValueError, KeyError, TypeError):
        return '"invalid request"'
