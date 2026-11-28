"""Load rebuilt native AST observers with new binary and source fingerprints."""

import hashlib
import importlib
import json
import os
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[3]
HERE = Path(__file__).parent
_dll_handles = []


def load(name):
    receipt = json.loads((HERE / "ast-oracles.json").read_text(encoding="utf-8"))
    module = receipt["modules"][name]
    for relative, expected in module["files"].items():
        if hashlib.sha256((ROOT / relative).read_bytes()).hexdigest() != expected:
            raise RuntimeError(f"Native AST binary changed: {relative}")
    directory = Path(module["directory"])
    if os.name == "nt":
        _dll_handles.append(os.add_dll_directory(str(directory)))
    sys.path.insert(0, str(directory))
    oracle = importlib.import_module(module["module"])
    if Path(oracle.__file__).resolve().parent != directory.resolve():
        raise RuntimeError("The AST observer loaded from a different directory")
    original = Path(receipt["source"]) / "src/libtriton"
    for relative, expected in module.get("native_source_sha256", {}).items():
        if hashlib.sha256((Path(receipt["source"]) / relative).read_bytes()).hexdigest() != expected:
            raise RuntimeError(f"Native AST source changed: {relative}")
    for row in getattr(oracle, "source_fingerprints", "").strip("|").split("|"):
        if not row:
            continue
        relative, expected = row.split("=")
        if hashlib.sha256((original / relative).read_bytes()).hexdigest() != expected:
            raise RuntimeError(f"Native AST source changed: {relative}")

    def scenario(request: str) -> str:
        try:
            value = json.loads(request)
            if name == "lowlevel":
                if (type(value) is not dict or set(value) != {"case", "value", "width", "other"}
                        or any(type(v) is not int or v < 0 or v > 4294967295 for v in value.values())
                        or value["case"] > 8 or not 1 <= value["width"] <= 512
                        or (value["case"] == 5 and value["other"] > 10000)):
                    return '"invalid request"'
                return oracle.observe(value["case"], value["value"], value["width"], value["other"])
            if type(value) is not dict or type(value.get("ops")) is not list:
                return '"invalid request"'
            if len(value["ops"]) > 1000 or any(type(op) is not dict for op in value["ops"]):
                return '"invalid request"'
            return json.dumps(oracle.scenario(value["ops"]), ensure_ascii=False, sort_keys=True, separators=(",", ":"))
        except (ValueError, TypeError, KeyError, UnicodeError, OverflowError):
            return '"invalid request"'

    return scenario
