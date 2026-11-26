"""Record dependency-lifetime callbacks before correcting the reviewed implementation gap."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/symbolic-assignment-unit"
TARGET = ROOT / "rust/symbolic-assignment-integration/lifetime-record"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Preserve the existing corpus and add a separately sealed native lifetime observer."""
    assert not (HERE / "lifetime-seal.json").exists()
    for name in ("cases.jsonl", "recorded-from.json", "rust-anything.json"):
        shutil.copyfile(UNIT / name, HERE / ("pre-lifetime-" + name))
    inputs = [dict(fn="lifetime", args=[json.dumps(dict(arch=arch, memory=memory, fold=fold))]) for arch in range(2) for memory in range(2) for fold in range(2)]
    (HERE / "lifetime-inputs.jsonl").write_text("".join(json.dumps(row) + "\n" for row in inputs))
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    for command in (["bridge", ROOT / "rust/reference", "symbolic_assignment_lifetime.py", "--name", "ferriton-symbolic-assignment-lifetime", "--out", TARGET], ["record", TARGET, "--inputs", HERE / "lifetime-inputs.jsonl"]):
        if command[0] == "bridge" and (TARGET / "rust-anything.json").exists(): continue
        result = subprocess.run([str(TOOL), *map(str, command)], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
        (HERE / ("lifetime-" + command[0] + ".log")).write_text(result.stdout + result.stderr)
        if result.returncode: raise RuntimeError(result.stdout + result.stderr)
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from symbolic_assignment_lifetime import lifetime
    cases = [json.loads(line) for line in (TARGET / "cases.jsonl").read_text(encoding="utf-8").splitlines()]
    for repeat in range(2):
        for row in cases: assert lifetime(*row["args"]) == row["ok"]
    for row in cases:
        if json.loads(row["ok"]) != "invalid request": print(row["args"], row["ok"])
    (UNIT / "cases.jsonl").write_bytes((HERE / "pre-lifetime-cases.jsonl").read_bytes() + (TARGET / "cases.jsonl").read_bytes())
    manifest = json.loads((UNIT / "rust-anything.json").read_text())
    manifest["exports"] += json.loads((TARGET / "rust-anything.json").read_text())["exports"]
    manifest["unit"] = "symbolic_assignment_lifetime.py"
    (UNIT / "rust-anything.json").write_text(json.dumps(manifest, indent=2) + "\n")
    shutil.copyfile(TARGET / "recorded-from.json", UNIT / "recorded-from.json")
    paths = [ROOT / "rust/reference/symbolic_assignment_lifetime.py", HERE / "lifetime-inputs.jsonl", TARGET / "cases.jsonl", TARGET / "recorded-from.json", UNIT / "cases.jsonl", UNIT / "recorded-from.json", UNIT / "rust-anything.json"]
    (HERE / "lifetime-seal.json").write_text(json.dumps(dict(cases=len(cases), native_repeats=2, sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}), indent=2) + "\n")


if __name__ == "__main__":
    main()
