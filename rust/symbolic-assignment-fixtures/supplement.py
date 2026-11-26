"""Supplement the preserved binding-error corpus with complete native observations."""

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
AUDIT = ROOT / "rust/symbolic-assignment-integration"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Keep initial expected bytes intact while adding an independent complete observer."""
    assert not (HERE / "complete-seal.json").exists()
    shutil.copyfile(UNIT / "cases.jsonl", HERE / "initial-cases.jsonl")
    shutil.copyfile(UNIT / "recorded-from.json", HERE / "initial-recorded-from.json")
    source = (ROOT / "rust/reference/symbolic_assignment.py").read_text(encoding="utf-8")
    source = source.replace("def scenario(request: str)", "def complete(request: str)")
    source = source.replace('[expr.getType(), expr.getOriginRegister().getId(), str(expr.getOriginMemory().getAddress()), expr.getOriginMemory().getSize(), _node(expr.getAst())]', '[expr.getType(), expr.getOrigin().getId() if expr.getType() == 1 else None, _node(expr.getAst())]')
    reference = ROOT / "rust/reference/symbolic_assignment_complete.py"
    reference.write_text(source, encoding="utf-8")
    inputs = [json.loads(line) for line in (HERE / "inputs.jsonl").read_text().splitlines()]
    for row in inputs: row["fn"] = "complete"
    (HERE / "complete-inputs.jsonl").write_text("".join(json.dumps(row) + "\n" for row in inputs))
    target = AUDIT / "complete-record"
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    for command in (["bridge", ROOT / "rust/reference", "symbolic_assignment_complete.py", "--name", "ferriton-symbolic-assignment-complete", "--out", target], ["record", target, "--inputs", HERE / "complete-inputs.jsonl"]):
        if command[0] == "bridge" and (target / "rust-anything.json").exists(): continue
        result = subprocess.run([str(TOOL), *map(str, command)], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
        (HERE / ("complete-" + command[0] + ".log")).write_text(result.stdout + result.stderr)
        if result.returncode: raise RuntimeError(result.stdout + result.stderr)
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from symbolic_assignment_complete import complete
    cases = [json.loads(line) for line in (target / "cases.jsonl").read_text(encoding="utf-8").splitlines()]
    for repeat in range(2):
        for row in cases: assert complete(*row["args"]) == row["ok"]
        print(f"Complete native repeat {repeat + 1}: {len(cases)} exact", flush=True)
    (UNIT / "cases.jsonl").write_bytes((HERE / "initial-cases.jsonl").read_bytes() + (target / "cases.jsonl").read_bytes())
    manifest = json.loads((UNIT / "rust-anything.json").read_text())
    manifest["exports"] += json.loads((target / "rust-anything.json").read_text())["exports"]
    manifest["unit"] = "symbolic_assignment_complete.py"
    manifest["size_sources"] = ["../oracle-native/triton-pinned/src/libtriton/context/context.cpp", "../oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicEngine.cpp"]
    (UNIT / "rust-anything.json").write_text(json.dumps(manifest, indent=2) + "\n")
    # Source provenance uses the same schema as the preceding multi-observer capability.
    old = json.loads((UNIT / "recorded-from.json").read_text())
    new = json.loads((target / "recorded-from.json").read_text())
    print("Provenance", json.dumps(old)[:500], json.dumps(new)[:500], flush=True)
    shutil.copyfile(target / "recorded-from.json", UNIT / "recorded-from.json")
    (HERE / "complete-seal.json").write_text(json.dumps(dict(cases=len(cases), native_repeats=2, sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in [reference, HERE / "complete-inputs.jsonl", target / "recorded-from.json", target / "cases.jsonl"]}), indent=2) + "\n")


if __name__ == "__main__":
    main()
