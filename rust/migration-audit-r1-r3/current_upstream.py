"""Record current-native results for unchanged historical inputs affected by the MOV fix."""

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
    """Fingerprint a native source, original recording or repeated current observation."""
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def main():
    """Observe every historical conflict twice with the current sibling oracle and compare Rust."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", type=Path, required=True)
    arguments = parser.parse_args()
    run = arguments.run.resolve()
    if not run.is_relative_to(HERE):
        raise RuntimeError("Supplement output must stay in the joint milestone.")
    import triton
    expected_folder = ROOT.parent / "Triton/.venv/Lib/site-packages"
    if not Path(triton.__file__).resolve().is_relative_to(expected_folder.resolve()):
        raise RuntimeError("Use the current sibling Triton .venv runtime.")
    sys.path.insert(0, str(ROOT / "rust/reference"))
    source = importlib.import_module("aarch64_simd")
    # This separate process preserves the historical adapter bytes and changes
    # only its oracle implementation, recording the changed upstream behavior.
    source._native = lambda: (triton, None)
    handles = [os.add_dll_directory(str(path)) for path in (
        ROOT / "target/solver-native/z3-4.13.3-x64-win/bin",
        ROOT / "target/solver-native/bitwuzla-shared",
        ROOT / "target/llvm-native/clang+llvm-20.1.8-x86_64-pc-windows-msvc/bin",
        Path(sys.base_prefix),
    ) if path.exists()]
    report = json.loads((run / "conflicts/aarch64-simd-unit.json").read_text(encoding="utf-8"))
    corpus = [json.loads(line) for line in (ROOT / "rust/aarch64-simd-unit/cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    library = ROOT / "target/debug/ferriton_aarch64_simd.dll"
    loader = importlib.machinery.ExtensionFileLoader("ferriton_aarch64_simd._native", str(library))
    spec = importlib.util.spec_from_file_location(loader.name, library, loader=loader)
    rust = importlib.util.module_from_spec(spec)
    loader.exec_module(rust)
    output = []
    stream = hashlib.sha256()
    for index, row in enumerate(corpus, 1):
        first = getattr(source, row["fn"])(*row["args"])
        second = getattr(source, row["fn"])(*row["args"])
        if first != second:
            raise RuntimeError(f"Nondeterministic current oracle case: {index}")
        actual = getattr(rust, row["fn"])(*row["args"])
        if first != actual:
            raise RuntimeError(f"Current-native/Rust mismatch remains: {index}")
        observed = {"historical_index": index, "fn": row["fn"], "args": row["args"], "ok": first}
        stream.update((json.dumps(observed, separators=(",", ":")) + "\n").encode("utf-8"))
        if first != row["ok"]:
            output.append(observed)
        if index % 1000 == 0:
            print(f"Current native/Rust SIMD {index}/{len(corpus)} exact", flush=True)
    wanted_indices = {row["index"] for row in report["mismatches"]}
    if {row["historical_index"] for row in output} != wanted_indices:
        raise RuntimeError("Current upstream changed additional cases beyond the recorded Rust conflicts.")
    folder = run / "current-upstream"
    folder.mkdir(exist_ok=True)
    path = folder / "aarch64-simd-unit.jsonl"
    data = "".join(json.dumps(row, separators=(",", ":")) + "\n" for row in output).encode("utf-8")
    if path.exists() and path.read_bytes() != data:
        raise RuntimeError("Refusing to overwrite a different current-native supplement.")
    path.write_bytes(data)
    files = [Path(__file__), ROOT / "rust/reference/aarch64_simd.py",
             ROOT / "rust/reference/aarch64_dataflow.py", ROOT / "rust/aarch64-simd-unit/cases.jsonl",
             ROOT / "rust/aarch64-simd-fixtures/programs.json", path,
             run / "conflicts/aarch64-simd-unit.json", library, Path(triton.__file__), Path(sys.executable),
             ROOT.parent / "Triton/src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp"]
    receipt = {"passed": True, "historical_conflicts": report["failed"], "current_native_matches": len(output),
               "full_current_native_rust_matches": len(corpus),
               "unchanged_current_native_matches_old_expected": len(corpus) - len(output),
               "full_current_observation_sha256": stream.hexdigest(),
               "native_repeats": 2, "original_cases_unchanged": True,
               "programs": sorted({json.loads(row["args"][0])["program"] for row in output}),
               "scope": "The current upstream MOV lane semantics intentionally differ from the historical pinned implementation; all exact original inputs are preserved.",
               "files": {str(path.resolve()): digest(path) for path in files}}
    (folder / "aarch64-simd-unit.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({key: value for key, value in receipt.items() if key != "files"}))


if __name__ == "__main__":
    main()
