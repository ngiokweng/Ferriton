"""Extend the native corpus with quantified width/candidate witnesses, preserving its exact prefix."""

import json
from pathlib import Path
import shutil
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "rust/reference"))
from synthesis import scenario
from inputs import request


def main():
    """Save repeatable new requests after all previously recorded inputs, including suite calls."""
    folder = Path(__file__).parent
    unit = ROOT / "rust/synthesis-unit"
    archive = ROOT / "rust/synthesis-integration/initial-recording"
    if archive.exists():
        raise RuntimeError("The initial recording is already archived")
    archive.mkdir()
    for path in (unit / "cases.jsonl", unit / "recorded-from.json", folder / "recording-seal.json", ROOT / "rust/reference/synthesis.py"):
        shutil.copyfile(path, archive / path.name)
    initial = [json.loads(line) for line in (unit / "cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    extras = []
    for width in (8, 16, 32, 64):
        x = ["var", 0, width, "x"]
        expanded = ["bvadd", x, ["bv", "0", width]]
        for op, reverse, value in (("bvadd", False, 37), ("bvand", False, 0x55), ("bvmul", False, 3), ("bvsub", True, 37), ("bvxor", False, 92)):
            literal = ["bv", str(value), width]
            expr = [op, literal, expanded] if reverse else [op, expanded, literal]
            for arch in (1, 2): extras.append(request(expr, arch=arch, flags=[True, False, False]))
    for width in (1, 7, 24, 65, 128, 256, 512):
        x = ["var", 0, width, "wide"]
        extras.append(request(["bvxor", x, x], flags=[False, False, True]))
    first = [scenario(json.dumps(arg)) for arg in extras]
    assert first == [scenario(json.dumps(arg)) for arg in extras]
    base = (folder / "inputs.jsonl").read_bytes()
    # Original suite calls are part of the prefix; they precede the new domain inputs.
    old_suite = initial[-12:]
    inputs = [{"fn": row["fn"], "args": row["args"]} for row in old_suite]
    inputs += [{"fn": "scenario", "args": [json.dumps(arg, separators=(",", ":"))]} for arg in extras]
    (folder / "complete-inputs.jsonl").write_bytes(base + "".join(json.dumps(row) + "\n" for row in inputs).encode("utf-8"))
    (folder / "extended-preflight.json").write_text(json.dumps({"cases": len(extras), "repeat_differences": [], "original_prefix_cases": len(initial)}, indent=2) + "\n", encoding="utf-8")
    print(f"{len(extras)} quantified width/candidate witnesses repeat exactly")


if __name__ == "__main__":
    main()
