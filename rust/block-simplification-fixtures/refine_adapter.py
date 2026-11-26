"""Separate callback test scaffolding from the exported observer without changing cases."""

import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/block-simplification-unit"
AUDIT = ROOT / "rust/block-simplification-integration"


def main():
    """Re-record source provenance while requiring identical expected bytes and native runs."""
    seal = json.loads((HERE / "recording-seal.json").read_text())
    assert not (HERE / "observer-seal.json").exists()
    reference = ROOT / "rust/reference/block_simplification.py"
    source = reference.read_text(encoding="utf-8")
    shutil.copyfile(reference, HERE / "initial-reference.py")
    shutil.copyfile(UNIT / "recorded-from.json", HERE / "initial-recorded-from.json")
    start = source.index("    trace = []\n    fired = False\n")
    end = source.index('    if fixture.get("unconfigured"): ctx = t.TritonContext()', start)
    helper = '\ndef _callbacks(ctx, t, trace, arg, names, arm):\n    """Install donor hooks whose native failures are returned by the observer as JSON."""\n' + source[start:end].replace("    trace = []\n", "", 1)
    new = source[:start] + "    trace = []\n    _callbacks(ctx, t, trace, arg, names, arm)\n" + source[end:]
    position = new.index("\ndef scenario(")
    new = new[:position] + helper + "\n" + new[position:]
    reference.write_text(new, encoding="utf-8")
    manifest = json.loads((UNIT / "rust-anything.json").read_text())
    manifest["exports"][0]["line"] = next(index for index,line in enumerate(new.splitlines(),1) if line.startswith("def scenario("))
    (UNIT / "rust-anything.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    spec = __import__("importlib.util", fromlist=["util"])
    module_spec = spec.spec_from_file_location("block_verify", UNIT / "verify.py")
    verifier = spec.module_from_spec(module_spec)
    module_spec.loader.exec_module(verifier)
    m = verifier.load()
    m.run("rust-anything", "record", UNIT, "--inputs", HERE / "inputs.jsonl", log="record-observer-refactor")
    wanted = seal["sha256"]["rust/block-simplification-unit/cases.jsonl"]
    assert hashlib.sha256((UNIT / "cases.jsonl").read_bytes()).hexdigest() == wanted, "Observer refactor changed expected results"
    sys.path.insert(0, str(ROOT / "rust/reference"))
    import block_simplification as native
    cases = m.rows(UNIT / "cases.jsonl")
    for repeat in range(2):
        for case in cases: assert native.scenario(*case["args"]) == case["ok"]
        print(f"Refactored observer native pass {repeat + 1}: {len(cases)} exact", flush=True)
    paths = [reference, UNIT / "recorded-from.json", UNIT / "cases.jsonl", HERE / "initial-reference.py", HERE / "initial-recorded-from.json"]
    (HERE / "observer-seal.json").write_text(json.dumps(dict(cases=len(cases), original_expected_bytes_unchanged=True, native_repeats=2, sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in paths}),indent=2)+"\n",encoding="utf-8")


if __name__ == "__main__":
    main()
