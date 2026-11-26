"""Add complete C++ query observations while retaining the initial binding-error corpus."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/context-taint-unit"
RECORD = ROOT / "rust/context-taint-integration/complete-record"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Record the added export independently and append only native-produced cases."""
    assert not (HERE / "complete-seal.json").exists()
    requests = [json.loads(line) for line in (HERE / "inputs.jsonl").read_text().split("\n") if line]
    for request in requests: request["fn"] = "complete"
    (HERE / "complete-inputs.jsonl").write_text("".join(json.dumps(row) + "\n" for row in requests), encoding="utf-8")
    for path in (UNIT / "cases.jsonl", UNIT / "recorded-from.json", HERE / "native/observe.cpp", HERE / "native/CMakeLists.txt", HERE / "native-build/Release/_context_taint_oracle.pyd"):
        name = "initial-" + path.name
        if path.name in ("observe.cpp", "_context_taint_oracle.pyd"):
            # Their initial bytes were captured before extending the native observer.
            continue
        target = HERE / name
        if not target.exists(): shutil.copyfile(path, target)
    source = (ROOT / "rust/reference/context_taint.py").read_text(encoding="utf-8-sig")
    source = source.replace("def scenario(request: str)", "def complete(request: str)")
    source = source.replace("ctx.isTainted(regs[0])", "native.is_tainted(ctx, 1 if arm else 2)")
    source = source.replace("ctx.isTainted(imm)", "native.is_tainted(ctx, 0)")
    source = source.replace("ctx.isTainted(dst)", "native.is_tainted(ctx, 3 if arm else 4)")
    reference = ROOT / "rust/reference/context_taint_complete.py"
    reference.write_text(source, encoding="utf-8")
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    sys.path.insert(0, str(ROOT / "rust/reference"))
    import context_taint_complete
    for arch in range(3):
        result = json.loads(context_taint_complete.complete(json.dumps(dict(arch=arch, mode=0, seed=3, action=4, entry=0))))
        assert not any(isinstance(v, dict) and "error" in v for _, v in result["outputs"]), result
    for command in (["bridge", ROOT / "rust/reference", "context_taint_complete.py", "--name", "ferriton-context-taint-complete", "--out", RECORD], ["record", RECORD, "--inputs", HERE / "complete-inputs.jsonl"]):
        if command[0] == "bridge" and (RECORD / "rust-anything.json").exists(): continue
        result = subprocess.run([str(TOOL), *map(str, command)], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
        (HERE / ("complete-" + command[0] + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode: raise RuntimeError(result.stdout + result.stderr)
    cases = [json.loads(line) for line in (RECORD / "cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    for repeat in range(2):
        for case in cases: assert context_taint_complete.complete(*case["args"]) == case["ok"], case["args"]
        print(f"Complete native repeat {repeat + 1}: {len(cases)} exact", flush=True)
    initial = (HERE / "initial-cases.jsonl").read_bytes()
    assert (UNIT / "cases.jsonl").read_bytes() == initial
    (UNIT / "cases.jsonl").write_bytes(initial + (RECORD / "cases.jsonl").read_bytes())
    manifest = json.loads((UNIT / "rust-anything.json").read_text())
    manifest["unit"] = "context_taint_complete.py"
    manifest["exports"] += json.loads((RECORD / "rust-anything.json").read_text())["exports"]
    manifest["size_sources"] = ["../oracle-native/triton-pinned/src/libtriton/context/context.cpp", "../oracle-native/triton-pinned/src/libtriton/engines/taint/taintEngine.cpp", "../oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicEngine.cpp"]
    (UNIT / "rust-anything.json").write_text(json.dumps(manifest, indent=2) + "\n")
    other = json.loads((RECORD / "recorded-from.json").read_text())
    (UNIT / "recorded-from.json").write_text(json.dumps(other, indent=2) + "\n")
    paths = [UNIT / "cases.jsonl", UNIT / "recorded-from.json", reference, HERE / "complete-inputs.jsonl", HERE / "native/observe.cpp", HERE / "native/CMakeLists.txt", HERE / "native-build/Release/_context_taint_oracle.pyd"]
    (HERE / "complete-seal.json").write_text(json.dumps(dict(cases=len(cases), native_repeats=2, sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}), indent=2) + "\n")


if __name__ == "__main__":
    main()
