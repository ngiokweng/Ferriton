"""Typed-API characterization transport; every observation calls pinned native CPUs."""
import hashlib
import json
from pathlib import Path
import sys

_root = Path(__file__).resolve().parents[1]
_native = _root / "oracle-native/cpu-probe-build/Release"
sys.path.insert(0, str(_native))
import _concrete_cpu_oracle as _oracle

assert Path(_oracle.__file__).resolve().parent == _native.resolve()
assert hashlib.sha256((_root / "oracle-native/triton.pyd").read_bytes()).hexdigest() == "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
_original = _root.parents[1] / "Triton/src/libtriton"
for _row in _oracle.source_fingerprints.strip("|").split("|"):
    _name, _sha = _row.split("=")
    assert hashlib.sha256((_original / _name).read_bytes()).hexdigest() == _sha, _name


def scenario(request: str) -> str:
    """Validate the typed transport, then call native CpuInterface operations."""
    try:
        root = json.loads(request)
        arch, ops = root["arch"], root["ops"]
        if type(arch) is not int or arch not in (32, 64) or type(ops) is not list:
            return '"invalid request"'
        for op in ops:
            name = op["op"]
            if name in ("info", "clear"):
                fields = ()
            elif name == "id":
                if type(op["name"]) is not str:
                    return '"invalid request"'
                op["name"].encode("utf-8")
                fields = ()
            elif name in ("reg", "read", "write"):
                fields = ("id",)
            elif name == "thumb":
                if type(op["value"]) is not bool:
                    return '"invalid request"'
                fields = ()
            elif name in ("mem_read", "mem_value", "mem_value_write", "mem_defined", "mem_clear", "exclusive", "is_exclusive"):
                fields = ("address", "size")
                if name == "exclusive" and type(op["tag"]) is not bool:
                    return '"invalid request"'
            elif name == "mem_write":
                fields = ("address",)
            elif name == "decode":
                fields = ("address",)
            else:
                return '"invalid request"'
            for field in fields:
                n = op[field]
                limit = (1 << 64) if field == "address" else ((1 << 32) if field == "id" else 4097)
                if type(n) is not int or not 0 <= n < limit:
                    return '"invalid request"'
            if "id" in fields and op["id"] != 0 and not 288 <= op["id"] <= 1305:
                return '"invalid request"'
            for field in ("data", "code"):
                if (field == "data" and name == "mem_write") or (field == "code" and name == "decode"):
                    s = op[field]
                    if type(s) is not str or len(s) % 2 or any(c not in "0123456789abcdef" for c in s):
                        return '"invalid request"'
                    if len(s) > 8192:
                        return '"invalid request"'
            if name in ("write", "mem_value_write"):
                s = op["value"]
                if type(s) is not str or not s.startswith("0x") or len(s) < 3 or any(c not in "0123456789abcdef" for c in s[2:]) or int(s, 16).bit_length() > 512:
                    return '"invalid request"'
        return json.dumps(_oracle.scenario(arch, ops), sort_keys=True, separators=(",", ":"))
    except (ValueError, KeyError, TypeError, UnicodeError, OverflowError):
        return '"invalid request"'
