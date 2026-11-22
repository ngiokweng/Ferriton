"""Thin transport to pinned native Modes, including native copies and clear."""

import json
import sys
from pathlib import Path

_root = Path(__file__).resolve().parents[1]
_native = _root / "oracle-native/cpu-probe-build/Release"
sys.path.insert(0, str(_native))
import _modes_oracle as _oracle

assert Path(_oracle.__file__).resolve().parent == _native.resolve(), "exact-source modes oracle required"
_lock = json.loads((_root / "source-lock.json").read_text(encoding="utf-8"))
for _attribute, _source in (
    ("source_sha256", "src/libtriton/modes/modes.cpp"),
    ("header_sha256", "src/libtriton/includes/triton/modes.hpp"),
    ("enums_sha256", "src/libtriton/includes/triton/modesEnums.hpp"),
):
    assert getattr(_oracle, _attribute) == _lock[_source], _source


def scenario(request: str) -> str:
    """Validate the whole request, then observe both native objects after each op."""
    try:
        ops = json.loads(request)["ops"]
        if not isinstance(ops, list):
            return '"invalid request"'
        for op in ops:
            name = op["op"]
            if name in ("snapshot", "save", "restore", "self_assign", "reset", "clear"):
                continue
            if name not in ("set", "query"):
                return '"invalid request"'
            mode = op["mode"]
            if type(mode) is not int or not 0 <= mode < 12:
                return '"invalid request"'
            if name == "set" and type(op["flag"]) is not bool:
                return '"invalid request"'
        return json.dumps(_oracle.scenario(ops), sort_keys=True, separators=(",", ":"))
    except (ValueError, KeyError, TypeError, UnicodeError, RecursionError):
        return '"invalid request"'
