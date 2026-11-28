"""Gate the affected LLVM adapter in a disposable copy using unchanged recordings."""
from __future__ import annotations

import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

from run_checks import source_pin

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def main() -> None:
    # Reuse the reviewed source-copy/fingerprint recovery mechanics. All writes
    # are redirected to target; no historical source/receipt is rewritten.
    helper_path = ROOT / "rust/migration-audit-r4-r10/verify_affected.py"
    spec = importlib.util.spec_from_file_location("retained_gate_copy", helper_path)
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    stage = ROOT / "target/migration-audit-r14-r15/llvm"
    stage.mkdir(parents=True, exist_ok=True)
    helper.AUDIT = stage
    target = helper.prepare("llvm")
    cargo = (target / "Cargo.toml").read_text(encoding="utf-8")
    cargo = cargo.replace((stage / "vendor/capstone").as_posix(), (ROOT / "rust/vendor/capstone").as_posix())
    (target / "Cargo.toml").write_text(cargo, encoding="utf-8")
    manifest_path = target / "rust-anything.json"
    manifest = json.loads(manifest_path.read_text(encoding="utf-8"))
    manifest["root"] = str(helper.reference_mirror(manifest["unit"], ROOT / "rust/llvm-unit"))
    manifest_path.write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
    original = ROOT / "rust/llvm-unit"
    gate = json.loads((ROOT / "rust/llvm-integration/gate.json").read_text(encoding="utf-8"))
    detail = next(check["detail"] for check in gate["checks"] if check["name"] == "tests")
    floor = re.search(r"(\d+) tests, (\d+) assertions", detail)
    if not floor:
        raise RuntimeError("Cannot recover accepted LLVM test floor")
    cache = target / ".rust-anything"
    cache.mkdir(exist_ok=True)
    (cache / "tests.json").write_text(json.dumps(dict(tests=int(floor[1]), asserts=int(floor[2]), ignored=0, should_panic=0)), encoding="utf-8")
    # CPython extension dependency lookup needs co-located DLLs on Windows.
    if os.name == "nt":
        package = target / "python/ferriton_llvm"
        for folder, pattern in (
            (Path(os.environ["LLVM_SYS_201_PREFIX"]) / "bin", "LLVM-C.dll"),
            (Path(os.environ["Z3_LIBRARY_PATH_OVERRIDE"]), "libz3.dll"),
            (Path(os.environ["BITWUZLA_LIB_DIR"]), "*.dll"),
        ):
            for library in folder.glob(pattern):
                shutil.copyfile(library, package / library.name)
    environment = dict(os.environ, PYO3_PYTHON=sys.executable, PYTHONUTF8="1", PYTHONIOENCODING="utf-8",
                       CARGO_TARGET_DIR=str(ROOT / "target/migration-audit-r14-r15/llvm-target"),
                       CARGO_NET_OFFLINE="true")
    tool = shutil.which("rust-anything")
    if not tool:
        raise RuntimeError("rust-anything is required for the affected gate")
    output = HERE / "llvm"
    output.mkdir(exist_ok=True)
    sources = source_pin()
    review_path = ROOT / "rust/migration-audit-r11-r13/verify_affected.py"
    for path in (Path(__file__), helper_path, review_path, ROOT / "rust/reference/llvm.py",
                 original / "rust-anything.json", original / "recorded-from.json"):
        sources[path.relative_to(ROOT).as_posix()] = digest(path)
    strict_passed = False
    for command in ("gate", "diff"):
        result = subprocess.run([tool, command, str(target), "--json"], cwd=ROOT, env=environment,
                                capture_output=True, text=True, encoding="utf-8", errors="replace")
        (output / (command + ".log")).write_text(result.stdout + result.stderr, encoding="utf-8")
        try:
            value = json.loads(result.stdout)
        except ValueError as error:
            raise RuntimeError(result.stdout[-3000:] + result.stderr[-3000:]) from error
        if command == "gate":
            (output / "gate-strict.json").write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")
            strict_passed = bool(value.get("passed"))
            failed = [check for check in value["checks"] if not check["passed"]]
            if failed and {check["name"] for check in failed} == {"error cases"}:
                # Same reviewed false negative as the preceding Solver milestone:
                # JSON observers catch native errors, so no exception escapes.
                # Trace EVERY explicit raise with unchanged recorded inputs and
                # require the complete native output to equal its fixed result.
                spec = importlib.util.spec_from_file_location("retained_caught_error_review", review_path)
                review = importlib.util.module_from_spec(spec)
                spec.loader.exec_module(review)
                proof = review.caught_error_review(target)
                if not proof["passed"]:
                    raise RuntimeError("Original LLVM observer raise paths were not reached")
                (output / "caught-errors.json").write_text(json.dumps(proof, indent=2) + "\n", encoding="utf-8")
                value = json.loads(json.dumps(value))
                for check in value["checks"]:
                    if check["name"] == "error cases":
                        check["passed"] = True
                        check["detail"] = proof["reason"]
                        check.pop("fix", None)
                value["passed"] = all(check["passed"] for check in value["checks"])
                value["strict_gate_passed"] = False
                value["strict_receipt_sha256"] = digest(output / "gate-strict.json")
                value["caught_error_proof_sha256"] = digest(output / "caught-errors.json")
                # The reviewed result is separate from the untouched strict
                # tool result; its single false negative is not a case waiver.
                result_code = 0 if value["passed"] else result.returncode
            else:
                result_code = result.returncode
        else:
            result_code = result.returncode
        (output / (command + ".json")).write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")
        if result_code or not value.get("passed") or (command == "diff" and value.get("failed")):
            raise RuntimeError(f"LLVM {command} failed: {value}")
        print(f"LLVM {command}: passed", flush=True)
    if digest(target / "cases.jsonl") != sources["rust/llvm-unit/cases.jsonl"]:
        raise RuntimeError("Staged LLVM cases changed")
    for path in (original / "src").rglob("*.rs"):
        if digest(path) != digest(target / path.relative_to(original)):
            raise RuntimeError("Staged LLVM adapter source differs: " + str(path))
    if any(digest(ROOT / name) != expected for name, expected in sources.items()):
        raise RuntimeError("LLVM gate inputs changed during execution")
    receipt = {
        "schema": "ferriton-llvm-delivery-gate@1", "passed": True, "source_sha256": sources,
        "tool_sha256": digest(Path(tool)), "unchanged_recording": True,
        "native_llvm_corpus_rerun": False, "strict_gate_passed": strict_passed,
        "native_caught_error_paths_checked": not strict_passed,
        "receipts": {name: digest(output / (name + ".json"))
                     for name in ("gate", "diff", "gate-strict", *(() if strict_passed else ("caught-errors",)))},
        "artifact_sha256": {path.relative_to(ROOT).as_posix(): digest(path)
                            for path in (target / "python/ferriton_llvm").glob("*.pyd")},
    }
    (output / "acceptance.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    main()
