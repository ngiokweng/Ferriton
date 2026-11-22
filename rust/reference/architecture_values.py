"""Thin JSON transport to pinned native BitsVector/Register/Immediate classes."""
import hashlib
import json
from pathlib import Path
import sys

_root = Path(__file__).resolve().parents[1]
_native = _root / "oracle-native/cpu-probe-build/Release"
sys.path.insert(0, str(_native))
import _architecture_values_oracle as _oracle

assert Path(_oracle.__file__).resolve().parent == _native.resolve()
_lock = json.loads((_root / "source-lock.json").read_text(encoding="utf-8"))
for _row in _oracle.source_fingerprints.strip("|").split("|"):
    _name, _sha = _row.split("=")
    assert _lock["src/libtriton/" + _name] == _sha, _name
assert hashlib.sha256((_root / "oracle-native/triton.pyd").read_bytes()).hexdigest() == "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"

# Only declared ARM identifiers plus INVALID are cast to the native enum.
_ids = {0}
import re
for _cpu in ("aarch64", "arm32"):
    _mapping = (_root / f"{_cpu}-unit/data/mapping.rs").read_text(encoding="utf-8")
    _ids.update(map(int, re.findall(r'^\((\d+), "', _mapping, flags=re.M)))


def scenario(request: str) -> str:
    """Prevalidate the entire request, then observe native state after every call."""
    try:
        root = json.loads(request)
        kind, ops = root["kind"], root["ops"]
        if kind not in ("range", "register", "immediate") or not isinstance(ops, list):
            return '"invalid request"'
        for op in ops:
            name = op["op"]
            fields = {}
            if name in ("snapshot", "reset", "save", "restore", "self_assign"):
                continue
            if name == "new":
                if kind == "range":
                    fields = {"high": 32, "low": 32}
                elif kind == "register":
                    fields = {"id": 32, "parent": 32, "high": 32, "low": 32}
                    if type(op["mutable"]) is not bool or type(op["name"]) is not str:
                        return '"invalid request"'
                    op["name"].encode("utf-8")
                else:
                    fields = {"value": 64, "size": 32}
            elif name in ("high", "low"):
                fields = {"value": 32}
            elif name == "bits":
                fields = {"high": 32, "low": 32}
            elif name == "cpu" and kind == "register":
                fields = {"arch": 32, "id": 32}
                if op["arch"] not in (32, 64):
                    return '"invalid request"'
            elif name == "set_value" and kind == "immediate":
                fields = {"value": 64, "size": 32}
            elif name == "float" and kind == "immediate":
                fields = {"bits": 64, "size": 32, "endian": 32}
                if op["endian"] not in (0, 1):
                    return '"invalid request"'
            elif kind != "range" and name == "subtracted":
                if type(op["value"]) is not bool:
                    return '"invalid request"'
                continue
            elif kind != "range" and name == "vector_index":
                if type(op["value"]) is not int or not -(1 << 31) <= op["value"] < (1 << 31):
                    return '"invalid request"'
                continue
            elif kind != "range" and name in ("shift", "shift_immediate", "shift_register", "extend", "extend_size", "vas"):
                fields = {"value": 32}
                if name in ("shift", "extend", "vas") and op["value"] > 15:
                    return '"invalid request"'
                if name == "shift_register" and op["value"] not in _ids:
                    return '"invalid request"'
            else:
                return '"invalid request"'
            for field, width in fields.items():
                value = op[field]
                if type(value) is not int or not 0 <= value < 1 << width:
                    return '"invalid request"'
            for field in ("id", "parent"):
                if field in fields and op[field] not in _ids:
                    return '"invalid request"'
        return json.dumps(_oracle.scenario(kind, ops), sort_keys=True, ensure_ascii=False, separators=(",", ":"))
    except (ValueError, KeyError, TypeError, UnicodeError, OverflowError):
        return '"invalid request"'
