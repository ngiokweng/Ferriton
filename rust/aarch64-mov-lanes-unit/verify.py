"""Reproduce current-native lane regression proofs without replacing historical evidence."""

import hashlib
import importlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile

UNIT = Path(__file__).resolve().parent
ROOT = UNIT.parents[1]
PYTHON = ROOT.parent / "Triton/.venv/Scripts/python.exe"


def write(name, value):
    """Store a proof receipt, archiving a previous differing version by its content hash."""
    path = UNIT / name
    output = (json.dumps(value, indent=2) + "\n").encode("utf-8")
    if path.exists() and path.read_bytes() != output:
        history = UNIT / "history"
        history.mkdir(exist_ok=True)
        digest = hashlib.sha256(path.read_bytes()).hexdigest()
        (history / (path.stem + "-" + digest + path.suffix)).write_bytes(path.read_bytes())
    path.write_bytes(output)


def main():
    """Build, diff, gate, bench and exercise every frozen case in all four shadow modes."""
    os.environ["PYO3_PYTHON"] = str(PYTHON)
    os.environ["PATH"] = str(PYTHON.parent) + os.pathsep + os.environ["PATH"]
    os.environ["PYTHONIOENCODING"] = "utf-8"
    subprocess.run([str(PYTHON), str(ROOT / "rust/aarch64-mov-lanes-fixtures/record.py"), "--verify"], cwd=ROOT, check=True)
    for command in ("build", "diff", "gate", "bench", "shadow"):
        arguments = ["rust-anything", command, str(UNIT)]
        if command == "shadow":
            staged = Path(tempfile.mkdtemp(prefix="mov-lanes-shadow-", dir=ROOT / "target")) / "ferriton_aarch64_mov_lanes_shadow.py"
            arguments.extend(["--out", str(staged)])
        if command in ("diff", "gate", "bench"):
            arguments.append("--json")
        result = subprocess.run(arguments, cwd=ROOT, capture_output=True, text=True, encoding="utf-8", check=True)
        if command == "shadow":
            target = UNIT / "shadow" / staged.name
            target.parent.mkdir(exist_ok=True)
            if target.exists():
                assert target.read_bytes() == staged.read_bytes(), "Generated shadow changed"
            else:
                target.write_bytes(staged.read_bytes())
        if command in ("diff", "gate", "bench"):
            value = json.loads(result.stdout)
            write(command + ".json", value)
            if command == "gate":
                assert value["passed"], value
            if command == "diff":
                assert value["passed"] == value["total"] and not value["failed"], value
        print(command + " passed", flush=True)
    sys.path[:0] = [str(UNIT / "shadow"), str(UNIT / "python"), str(ROOT / "rust/reference")]
    corpus = [json.loads(line) for line in (UNIT / "cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    results = {}
    switch = "RUST_ANYTHING_UNIT_FERRITON_AARCH64_MOV_LANES"
    for mode in ("old", "shadow", "new", "original-override"):
        os.environ.pop(switch, None)
        os.environ["RUST_ANYTHING_MODE"] = "new" if mode == "original-override" else mode
        if mode == "original-override":
            os.environ[switch] = "original"
        sys.modules.pop("ferriton_aarch64_mov_lanes_shadow", None)
        shadow = importlib.import_module("ferriton_aarch64_mov_lanes_shadow")
        for case in corpus:
            assert getattr(shadow, case["fn"])(*case["args"]) == case["ok"], case["args"]
        assert not shadow.stats["mismatches"], shadow.stats
        results[mode] = {"cases": len(corpus), **shadow.stats}
        print("shadow " + mode + " passed", flush=True)
    write("shadows.json", results)


if __name__ == "__main__":
    main()
