"""Re-record the six unchanged ARM-form inputs whose native MOV semantics changed upstream."""

import argparse
import hashlib
import importlib
import importlib.machinery
import importlib.util
import json
import os
from pathlib import Path
import sys


ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def digest(path):
    """Fingerprint exact original inputs, current native sources or repeated observations."""
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def main():
    """Observe all six changed historical calls twice and require exact final Rust results."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", type=Path, required=True)
    arguments = parser.parse_args()
    run = arguments.run.resolve()
    if not run.is_relative_to(HERE):
        raise RuntimeError("Supplement output must stay inside the joint milestone.")
    import triton
    if not Path(triton.__file__).resolve().is_relative_to((ROOT.parent / "Triton/.venv/Lib/site-packages").resolve()):
        raise RuntimeError("Use the current sibling Triton .venv runtime.")
    handles = [os.add_dll_directory(str(path)) for path in (
        ROOT / "target/solver-native/z3-4.13.3-x64-win/bin", ROOT / "target/solver-native/bitwuzla-shared",
        ROOT / "target/llvm-native/clang+llvm-20.1.8-x86_64-pc-windows-msvc/bin", Path(sys.base_prefix),
    ) if path.exists()]
    sys.path.insert(0, str(ROOT / "rust/reference"))
    source = importlib.import_module("arm_instruction_forms")
    source._native = lambda: (triton, None)
    library = ROOT / "target/debug/ferriton_arm_instruction_forms.dll"
    loader = importlib.machinery.ExtensionFileLoader("ferriton_arm_instruction_forms._native", str(library))
    spec = importlib.util.spec_from_file_location(loader.name, library, loader=loader)
    rust = importlib.util.module_from_spec(spec)
    loader.exec_module(rust)
    report_path = run / "conflicts/arm-instruction-forms-unit.json"
    report = json.loads(report_path.read_text(encoding="utf-8"))
    corpus_path = ROOT / "rust/arm-instruction-forms-unit/cases.jsonl"
    corpus = [json.loads(line) for line in corpus_path.read_text(encoding="utf-8").split("\n") if line]
    programs_path = ROOT / "rust/arm-instruction-forms-fixtures/programs.json"
    programs = json.loads(programs_path.read_text(encoding="utf-8"))
    rows = []
    for changed in report["mismatches"]:
        row = corpus[changed["index"] - 1]
        if row["fn"] != changed["fn"] or row["args"] != changed["args"] or {"ok": row["ok"]} != changed["expected"]:
            raise RuntimeError("Historical conflict input identity changed.")
        request = json.loads(row["args"][0])
        program = programs[request["program"]]
        if "prepared" in program or not program["name"].startswith("mov-"):
            raise RuntimeError("A conflict lies outside source-defined decoded MOV lane forms.")
        first = getattr(source, row["fn"])(*row["args"])
        second = getattr(source, row["fn"])(*row["args"])
        actual = getattr(rust, row["fn"])(*row["args"])
        if first != second or first != actual or {"ok": actual} != changed["actual"] or first == row["ok"]:
            raise RuntimeError(f"Changed native/Rust case does not match exactly: {changed['index']}")
        rows.append({"historical_index": changed["index"], "fn": row["fn"], "args": row["args"], "ok": first})
    folder = run / "current-upstream"
    folder.mkdir(exist_ok=True)
    path = folder / "arm-instruction-forms-unit.jsonl"
    data = "".join(json.dumps(row, separators=(",", ":")) + "\n" for row in rows).encode("utf-8")
    if path.exists() and path.read_bytes() != data:
        raise RuntimeError("Refusing to overwrite a changed native supplement.")
    path.write_bytes(data)
    files = [Path(__file__), ROOT / "rust/reference/arm_instruction_forms.py", ROOT / "rust/reference/arm32_execution.py",
             ROOT / "rust/reference/aarch64_dataflow.py", corpus_path, programs_path, report_path, library,
             path, Path(triton.__file__), Path(sys.executable),
             ROOT.parent / "Triton/src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp"]
    receipt = {"passed": True, "historical_conflicts": report["failed"], "current_native_matches": len(rows),
               "native_repeats": 2, "original_cases_unchanged": True,
               "programs": [{"index": index, "name": programs[index]["name"], "opcode": programs[index]["code"]}
                            for index in sorted({json.loads(row["args"][0])["program"] for row in rows})],
               "scope": "Only the six exact changed decoded MOV-lane inputs were re-recorded; unchanged ARM forms retain the preserved original source/corpus proof.",
               "files": {str(path.resolve()): digest(path) for path in files}}
    (folder / "arm-instruction-forms-unit.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({key: value for key, value in receipt.items() if key != "files"}))


if __name__ == "__main__":
    main()
