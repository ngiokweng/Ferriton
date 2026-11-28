"""Join independently source-bound R11/R12/R13 receipts without rerunning their workloads."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tomllib
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def digest(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def read(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def check_sources(values: dict[str, str]) -> None:
    for relative, expected in values.items():
        if digest(ROOT / relative) != expected:
            raise RuntimeError(f"Stale source receipt: {relative}")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--performance-label", default="final")
    args = parser.parse_args()
    label = args.performance_label
    if not label or any(c not in "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-_" for c in label):
        parser.error("Invalid performance label")
    performance_suffix = "" if label == "final" else "-" + label
    files = {
        "workspace": HERE / "workspace/acceptance.json",
        "features": HERE / "environment/feature-matrix.json",
        "libc_execution": ROOT / "rust/libc-stubs-execution-integration/validation.json",
        "performance": HERE / ("performance-validation" + performance_suffix + ".json"),
        "sdk_installation": HERE / "sdk-installation.json",
        "affected_gates": HERE / "affected-gates/validation.json",
        "libc_gate": ROOT / "rust/libc-stubs-execution-integration/gate.json",
        "libc_native_repeats": ROOT / "rust/libc-stubs-execution-integration/native-repeats.json",
        "libc_shadows": ROOT / "rust/libc-stubs-execution-integration/shadows.json",
        "direct_sdk_performance": HERE / ("performance-core-" + label + ".json"),
    }
    receipts = {name: read(path) for name, path in files.items()}
    for name, receipt in receipts.items():
        if not receipt.get("passed"):
            raise RuntimeError(f"Acceptance has not passed: {name}")
        for key in ("source_sha256", "sources_sha256", "source_hashes"):
            if key in receipt:
                check_sources(receipt[key])
    workspace = receipts["workspace"]
    if set(workspace["checks"]) != {"fmt", "check", "clippy", "tests", "debug", "release"}:
        raise RuntimeError("Workspace acceptance is incomplete")
    if not all(check["passed"] for check in workspace["checks"].values()):
        raise RuntimeError("A workspace check failed")
    if workspace["checks"]["tests"]["passed_tests"] < 1427:
        raise RuntimeError("Workspace tests fell below the retained baseline plus the new regression tests")
    if len(receipts["features"]["configurations"]) != 8:
        raise RuntimeError("The backend matrix does not contain all eight combinations")
    for name, configuration in receipts["features"]["configurations"].items():
        if not configuration["passed"] or any(configuration[key]["exit_code"] for key in ("clippy", "tests")):
            raise RuntimeError(f"Backend combination failed: {name}")
        flags = configuration["tests"]["command"]
        if "--features" in flags and any(not flag.startswith("ferriton/") for flag in flags[flags.index("--features") + 1].split(",")):
            raise RuntimeError("Backend tests did not exercise facade feature forwarding")
    libc = receipts["libc_execution"]
    if (libc["symbols"], libc["recorded_cases"], libc["gate_checks"]) != (79, 592, 14):
        raise RuntimeError("The complete libc execution contract was not checked")
    for name, expected in libc.get("evidence_sha256", {}).items():
        if digest(ROOT / "rust/libc-stubs-execution-integration" / name) != expected:
            raise RuntimeError("A libc execution receipt changed after validation: " + name)
    libc_gate = receipts["libc_gate"]
    if len(libc_gate["checks"]) != 14 or not all(check["passed"] for check in libc_gate["checks"]):
        raise RuntimeError("The new libc gate is incomplete")
    diff_path = ROOT / "rust/libc-stubs-execution-integration/diff.json"
    libc_diff = read(diff_path)
    files["libc_diff"] = diff_path
    if (libc_diff["total"], libc_diff["passed"], libc_diff["failed"]) != (592, 592, 0):
        raise RuntimeError("The new libc exact replay failed")
    repeats = receipts["libc_native_repeats"]
    symbols = read(ROOT / "rust/libc-stubs-execution-fixtures/inventory.json")["symbols"]
    if len(repeats["repeats"]) != 2:
        raise RuntimeError("The native libc was not replayed twice")
    for repeat in repeats["repeats"]:
        if repeat["failures"] or repeat["symbols"] != symbols or (repeat["cases"], repeat["guest_calls"]) != (592, 393):
            raise RuntimeError("A native libc repeat did not execute the complete contract")
    if repeats["repeats"][0]["output_sha256"] != repeats["repeats"][1]["output_sha256"]:
        raise RuntimeError("Native libc repetitions disagree")
    if digest(ROOT / "rust/arm-context-core/src/stubs/aarch64-libc.bin") != repeats["image_sha256"]:
        raise RuntimeError("The native-checked libc image changed")
    modes = receipts["libc_shadows"]["modes"]
    if {mode["mode"] for mode in modes} != {"default", "old", "shadow", "new"}:
        raise RuntimeError("A libc shadow mode was omitted")
    for mode in modes:
        if mode["total"] != 592 or mode["mismatches"] or mode["comparison_mismatches"]:
            raise RuntimeError("Libc shadow output changed")
        if mode["mode"] in ("default", "shadow") and (not mode["native_loaded"] or mode["compared"] != 592):
            raise RuntimeError("Libc shadow mode did not actually compare the Rust implementation")
    affected = receipts["affected_gates"]
    affected_pin = read(HERE / "affected-gates/source-pin.json")
    identity = hashlib.sha256(json.dumps(affected_pin, sort_keys=True).encode()).hexdigest()
    if identity != affected["source_pin_sha256"]:
        raise RuntimeError("Affected gates do not refer to the saved source pin")
    check_sources(affected_pin)
    required_gates = {"aarch64", "solver", "synthesis", "libc-stubs", "memory-image",
                      "ast-foundation", "ast-bitvector", "ast-transform", "ast-predicate",
                      "ast-statement", "ast-lowlevel"}
    if set(affected["gates"]) != required_gates:
        raise RuntimeError("An affected gate was omitted")
    for name, gate in affected["gates"].items():
        original = ROOT / "rust" / (name + "-unit/cases.jsonl")
        if not gate["passed"] or digest(original) != gate["unchanged_cases_sha256"]:
            raise RuntimeError(f"Affected recording changed: {name}")
        suffix = "reviewed" if gate["accounting_reviewed"] else "strict"
        proof = read(HERE / "affected-gates" / f"{name}-{suffix}.json")
        if not proof["passed"] or not all(check["passed"] for check in proof["checks"]):
            raise RuntimeError(f"Affected gate check failed: {name}")
        for source in proof.get("reviewed_accounting", {}).get("size", {}).get("sources", []):
            if digest(Path(source["source"])) != source["sha256"]:
                raise RuntimeError(f"Reviewed native size source changed: {source['source']}")
    sdk = receipts["sdk_installation"]
    if not sdk.get("all_features_checked"):
        raise RuntimeError("The extracted SDK's enabled backend sources were not checked")
    if digest(ROOT / sdk["archive"]) != sdk["archive_sha256"]:
        raise RuntimeError("The SDK archive changed after installation acceptance")
    if digest(ROOT / "rust/distribution/consumer.rs") != sdk["consumer_sha256"]:
        raise RuntimeError("The installed consumer changed after acceptance")
    if digest(ROOT / "rust/distribution/verify_sdk.py") != sdk["verifier_sha256"]:
        raise RuntimeError("The SDK verifier changed after acceptance")
    with zipfile.ZipFile(ROOT / sdk["archive"]) as archive:
        manifest = next(name for name in archive.namelist() if name.endswith("/SDK-MANIFEST.json"))
        inventory = json.loads(archive.read(manifest))
    for source in inventory["source_files"]:
        if digest(ROOT / source["source"]) != source["sha256"]:
            raise RuntimeError("The installed SDK contains stale source: " + source["source"])

    # Old recordings and receipts remain tracked and unchanged; the new machine's
    # line endings are respected by Git rather than rewritten to old absolute paths.
    changed = subprocess.check_output(["git", "diff", "--name-only", "HEAD"], cwd=ROOT, text=True).splitlines()
    historical = [name for name in changed if name.startswith("rust/") and
                  (name.endswith(".json") or name.endswith(".jsonl"))]
    if historical:
        raise RuntimeError(f"Historical evidence changed: {historical}")
    original_lock = tomllib.loads(subprocess.check_output(
        ["git", "show", "HEAD:Cargo.lock"], cwd=ROOT, text=True))["package"]
    current_lock = tomllib.loads((ROOT / "Cargo.lock").read_text(encoding="utf-8"))["package"]
    registry = lambda packages: {(row["name"], row["version"], row["source"]): row.get("checksum")
                                 for row in packages if row.get("source")}
    old, current = registry(original_lock), registry(current_lock)
    if any(current.get(key) != checksum for key, checksum in old.items()):
        raise RuntimeError("A historical registry version or checksum changed")
    performance = receipts["performance"]
    if performance.get("label", "final") != label or receipts["direct_sdk_performance"]["label"] != label:
        raise RuntimeError("Performance receipts use different measurement generations")
    if not performance["all_workloads_at_least_native_speed"] or performance["residual_slowdowns"]:
        raise RuntimeError("R12 performance acceptance failed: a complete workload is slower than native")
    if any(row["speedup"] < 1 for row in performance["rows"]):
        raise RuntimeError("R12 contains a slower complete workload")
    if len(performance["corpora"]) != 10 or len(performance["rows"]) != 11:
        raise RuntimeError("The known performance workload inventory is incomplete")
    if performance["recorded_adapter_cases"] != 17805 or performance["native_and_rust_exact_replays"] != 35610:
        raise RuntimeError("A complete performance corpus was omitted")
    for name, corpus in performance["corpora"].items():
        if corpus["native_matches"] != corpus["cases"] or corpus["rust_matches"] != corpus["cases"]:
            raise RuntimeError(f"Performance corpus mismatch: {name}")
    for name, expected in performance["evidence_sha256"].items():
        if digest(HERE / name) != expected:
            raise RuntimeError(f"A measured performance receipt changed: {name}")
    for filename, expected in performance["artifact_sha256"].items():
        if digest(Path(filename)) != expected:
            raise RuntimeError(f"A measured artifact changed: {filename}")
    if digest(ROOT / "target/performance-core/release/ferriton-performance-consumer.exe") != receipts["direct_sdk_performance"]["artifact_sha256"]:
        raise RuntimeError("The directly measured Rust SDK consumer changed")
    result = {
        "schema": "ferriton-migration-audit-r11-r13@1", "passed": True,
        "scope": "R11 all-symbol execution, R12 measured optimization, R13 Rust source SDK",
        "libc_symbols_executed": 79, "new_recorded_cases": 592,
        "workspace_tests": workspace["checks"]["tests"]["passed_tests"],
        "backend_configurations": 8, "sdk_archive_sha256": sdk["archive_sha256"],
        "affected_gates": len(affected["gates"]),
        "affected_gate_cases": sum(gate["cases"] for gate in affected["gates"].values()),
        "performance_residual_slowdowns": performance["residual_slowdowns"],
        "all_workloads_at_least_native_speed": performance["all_workloads_at_least_native_speed"],
        "historical_evidence_changed": historical, "registry_pins_preserved": len(old),
        "receipts": {name: {"path": path.relative_to(ROOT).as_posix(), "sha256": digest(path)}
                     for name, path in files.items()},
        "verifier_sha256": digest(Path(__file__)),
        "platform": "Windows x64 MSVC", "python_or_cpp_replacement_package": False,
    }
    (HERE / "validation.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({key: result[key] for key in
                      ("passed", "libc_symbols_executed", "workspace_tests", "backend_configurations")}))


if __name__ == "__main__":
    main()
