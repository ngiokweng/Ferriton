"""Append complete C++ exports while preserving the initial Python-binding corpus exactly."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/symbolic-export-unit"
STAGE = ROOT / "rust/symbolic-export-integration/native-recording"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"


def main():
    """Record fresh native C++ truth twice, then append it without modifying earlier cases."""
    assert not (HERE / "supplement-seal.json").exists()
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    for source, dest in ((UNIT / "cases.jsonl", HERE / "initial-cases.jsonl"),
                         (UNIT / "recorded-from.json", HERE / "initial-recorded-from.json")):
        assert not dest.exists()
        shutil.copyfile(source, dest)
    initial = (UNIT / "cases.jsonl").read_bytes()
    requests = [json.loads(line) for line in (HERE / "inputs.jsonl").read_text(encoding="utf-8").split("\n") if line]
    for request in requests: request["fn"] = "full_scenario"
    for case in (97, 98):
        for representation in range(3):
            for comments in (False, True):
                for assertions in (False, True):
                    requests.append(dict(fn="full_scenario", args=[json.dumps(dict(case=case, representation=representation, comments=comments, assertions=assertions))]))
    inputs = HERE / "supplement-inputs.jsonl"
    inputs.write_text("".join(json.dumps(row) + "\n" for row in requests), encoding="utf-8")
    for command in (["bridge", ROOT / "rust/reference", "symbolic_export_complete.py", "--name", "ferriton-symbolic-export", "--out", STAGE],
                    ["record", STAGE, "--inputs", inputs]):
        result = subprocess.run([str(TOOL), *map(str, command)], cwd=ROOT, capture_output=True, encoding="utf-8", errors="replace")
        (ROOT / "rust/symbolic-export-integration" / ("supplement-" + command[0] + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
        if result.returncode: raise RuntimeError(result.stdout + result.stderr)
    sys.path.insert(0, str(ROOT / "rust/reference"))
    import symbolic_export_complete as original
    cases = [json.loads(line) for line in (STAGE / "cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    for repeat in range(2):
        assert all(original.full_scenario(*case["args"]) == case["ok"] for case in cases)
        print(f"C++ supplement pass {repeat+1}: {len(cases)} exact", flush=True)
    with (UNIT / "cases.jsonl").open("ab") as output:
        output.write((STAGE / "cases.jsonl").read_bytes())
    assert (UNIT / "cases.jsonl").read_bytes().startswith(initial)
    manifest = json.loads((UNIT / "rust-anything.json").read_text())
    extra = json.loads((STAGE / "rust-anything.json").read_text())
    manifest["unit"] = "symbolic_export_complete.py"
    manifest["exports"] += extra["exports"]
    manifest["size_sources"] = ["../reference/symbolic_export.py", "../reference/symbolic_export_complete.py",
        "../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToPython.cpp",
        "../oracle-native/triton-pinned/src/libtriton/engines/lifters/liftingToSMT.cpp"]
    (UNIT / "rust-anything.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    shutil.copyfile(STAGE / "recorded-from.json", UNIT / "recorded-from.json")
    paths = [UNIT / "cases.jsonl", UNIT / "recorded-from.json", ROOT / "rust/reference/symbolic_export_complete.py",
             HERE / "supplement-inputs.jsonl", HERE / "native/observe.cpp", HERE / "native/CMakeLists.txt",
             HERE / "native-build/Release/_symbolic_export_oracle.pyd",
             ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release/triton.dll"]
    seal = dict(initial_cases=1375, supplemental_cases=len(cases), native_repeats=2,
        original_cases_exact_prefix=True, sha256={p.relative_to(ROOT).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest() for p in paths})
    (HERE / "supplement-seal.json").write_text(json.dumps(seal, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
