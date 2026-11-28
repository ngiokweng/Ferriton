"""Reproduce or join the current R14/R15 local acceptance, retaining platform gaps."""
from __future__ import annotations

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import zipfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def digest(path: Path, normalize: bool = False) -> str:
    data = path.read_bytes()
    return hashlib.sha256(data.replace(b"\r\n", b"\n") if normalize else data).hexdigest()


def read(path: Path) -> dict:
    return json.loads(path.read_text(encoding="utf-8"))


def require(condition: bool, message: str) -> None:
    if not condition:
        raise RuntimeError(message)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run", action="store_true", help="Execute all local checks before joining receipts")
    parser.add_argument("--offline", action="store_true")
    parser.add_argument("--native-root", type=Path, help="Also compare original headers/tests against their clean reference checkout")
    args = parser.parse_args()
    network = ["--offline"] if args.offline else []
    native = ["--native-root", str(args.native_root.resolve())] if args.native_root else []
    archive = ROOT / "target/distribution/r14-r15/ferriton-0.1.0-sdk.zip"

    def run(script: str, *flags: str) -> None:
        subprocess.run([sys.executable, str(ROOT / script), *flags], cwd=ROOT, check=True)

    run("rust/migration-audit-r14-r15/preserve.py")
    if args.run:
        run("rust/migration-audit-r14-r15/run_checks.py", "--backends", *network)
        run("rust/migration-audit-r14-r15/check_llvm.py")
        run("rust/migration-audit-r14-r15/platform/test_llvm_build.py")
        run("rust/distribution/build_sdk.py", "--out", str(archive.parent), *network)
        run("rust/distribution/verify_sdk.py", "--archive", str(archive), "--receipt",
            str(HERE / "sdk-installation.json"), "--all-features", *network)
        run("rust/distribution/verify_sdk.py", "--archive", str(archive), "--receipt",
            str(HERE / "sdk-default-installation.json"), *network)
    run("rust/migration-audit-r14-r15/contracts.py", *native)
    contract_tests = subprocess.run([sys.executable, str(HERE / "contracts-tests.py")], cwd=ROOT,
                                    capture_output=True, text=True, encoding="utf-8", errors="replace")
    test_summary = contract_tests.stdout + contract_tests.stderr
    match = re.search(r"Ran (\d+) tests?", test_summary)
    require(contract_tests.returncode == 0 and match is not None and int(match[1]) >= 5,
            "Contract validator regressions failed: " + test_summary)
    files = {
        "checks": HERE / "checks/acceptance.json",
        "contracts": HERE / "contracts-validation.json",
        "sdk": HERE / "sdk-installation.json",
        "sdk_default": HERE / "sdk-default-installation.json",
        "llvm_gate": HERE / "llvm/acceptance.json",
        "llvm_build_branches": HERE / "platform/llvm-build-validation.json",
    }
    values = {name: read(path) for name, path in files.items()}
    for name, value in values.items():
        require(value.get("passed"), f"Acceptance failed: {name}")
        for path, expected in value.get("source_sha256", {}).items():
            require(digest(ROOT / path, normalize=name == "contracts") == expected,
                    f"Stale {name} input: {path}")
    checks = values["checks"]
    require(set(checks["workspace"]) == {"fmt", "check", "clippy", "tests", "debug", "release"},
            "Workspace checks incomplete")
    require(len(checks["backends"]) == 8 and checks["all_backend_combinations_requested"],
            "All eight backend combinations are required")
    rows = [*checks["workspace"].values(), checks["public_solver_converters"]]
    rows += [check for configuration in checks["backends"].values() for check in configuration.values()]
    for check in rows:
        require(check["passed"] and check["exit_code"] == 0, "Current-source Cargo check failed")
        require(digest(HERE / "checks" / check["log"]) == check["log_sha256"], "Cargo log changed")
    require(checks["workspace"]["tests"]["passed_tests"] >= 1448, "Workspace test floor decreased")
    gate, diff = (read(HERE / "llvm" / (name + ".json")) for name in ("gate", "diff"))
    prior_gate = read(ROOT / "rust/llvm-integration/gate.json")
    require(len(gate["checks"]) == 14 and {check["name"] for check in gate["checks"]}
            == {check["name"] for check in prior_gate["checks"]}, "Affected LLVM gate is incomplete")
    require(gate["passed"] and all(check["passed"] for check in gate["checks"]), "Affected LLVM gate failed")
    require((diff["total"], diff["passed"], diff["failed"]) == (1481, 1481, 0), "Affected LLVM exact replay failed")
    for name, expected in values["llvm_gate"]["receipts"].items():
        require(digest(HERE / "llvm" / (name + ".json")) == expected, "Affected LLVM receipt changed")
    strict_gate = read(HERE / "llvm/gate-strict.json")
    if not strict_gate["passed"]:
        failed = [check["name"] for check in strict_gate["checks"] if not check["passed"]]
        require(failed == ["error cases"], "Unreviewed strict LLVM gate failure")
        proof = read(HERE / "llvm/caught-errors.json")
        require(proof["passed"] and len(proof["sites"]) == 2
                and all(site["exact_recorded_output"] for site in proof["sites"]), "Caught LLVM errors not proved")
        require(proof["cases_sha256"] == digest(ROOT / "rust/llvm-unit/cases.jsonl"), "Error proof cases changed")
        require(gate["strict_receipt_sha256"] == digest(HERE / "llvm/gate-strict.json")
                and gate["caught_error_proof_sha256"] == digest(HERE / "llvm/caught-errors.json"), "LLVM review proof changed")
    require(bool(values["llvm_gate"]["artifact_sha256"]), "Affected LLVM built artifact absent")
    for path, expected in values["llvm_gate"]["artifact_sha256"].items():
        require(digest(ROOT / path) == expected, "Affected LLVM built artifact changed")
    branches = values["llvm_build_branches"]
    require(digest(ROOT / branches["build_script"]) == branches["build_script_sha256"], "LLVM build-script proof is stale")
    require(digest(ROOT / branches["harness"]) == branches["harness_sha256"], "LLVM branch-test harness changed")
    require(len(branches["cases"]) >= 12 and all(case["passed"] for case in branches["cases"]), "LLVM branch checks incomplete")
    sdk = values["sdk"]
    require(sdk["host"]["system"] == "Windows" and "host: x86_64-pc-windows-msvc" in sdk["rustc_version"]
            and checks["host"].startswith("Windows"), "This local milestone requires matching Windows x64 MSVC receipts")
    require(len(sdk["commands"]) >= 8 and all(command["exit_code"] == 0 for command in sdk["commands"]),
            "SDK installation command evidence incomplete or failed")
    require(sdk["isolated_source_tree"] and not sdk["python_runtime_required"], "SDK is not independent")
    require(sdk["production_cores"] == 13 and sdk["all_features_checked"], "SDK scope incomplete")
    require(set(sdk["backend_runtime_executed"]) == {"z3", "bitwuzla", "llvm"}, "SDK backends were not executed")
    require(digest(archive) == sdk["archive_sha256"], "Installed SDK archive changed")
    require(digest(ROOT / "rust/distribution/consumer.rs") == sdk["consumer_sha256"], "SDK consumer changed")
    require(digest(ROOT / "rust/distribution/verify_sdk.py") == sdk["verifier_sha256"], "SDK verifier changed")
    default = values["sdk_default"]
    require(default["archive_sha256"] == sdk["archive_sha256"] and default["isolated_source_tree"]
            and not default["all_features_checked"] and not default["backend_runtime_executed"],
            "Default SDK installation does not match the same archive")
    require(len(default["commands"]) >= 6 and all(command["exit_code"] == 0 for command in default["commands"]),
            "Default SDK installation command evidence incomplete or failed")
    require(default["consumer_sha256"] == sdk["consumer_sha256"]
            and default["verifier_sha256"] == sdk["verifier_sha256"], "Default SDK verification inputs changed")
    with zipfile.ZipFile(archive) as bundle:
        manifest_name = next(name for name in bundle.namelist() if name.endswith("/SDK-MANIFEST.json"))
        inventory = json.loads(bundle.read(manifest_name))
        require(inventory["builder_sha256"] == digest(ROOT / "rust/distribution/build_sdk.py"), "SDK builder changed")
        for source in inventory["source_files"]:
            require(digest(ROOT / source["source"]) == source["sha256"], "SDK source changed: " + source["source"])
    baseline = read(HERE / "historical-baseline.json")
    contracts = values["contracts"]
    require(contracts["status_count"] == 15 and not contracts["errors"], "Contract/status inventory incomplete")
    require((contracts["production_cores"], contracts["facades"]) == (13, 1), "Contract production scope changed")
    workflow = ROOT / ".github/workflows/rust-sdk.yml"
    require(workflow.is_file(), "Platform workflow absent")
    maintained = [workflow, ROOT / "rust/MIGRATION_AUDIT.md", ROOT / "rust/MAP.md",
                  ROOT / "rust/GLOSSARY.md", ROOT / "rust/HANDOFF.md", ROOT / "rust/DECISIONS.md",
                  ROOT / "README.md", ROOT / "rust/migration-audit-r14-r15-plan.md"]
    maintained += list(HERE.glob("*.py")) + list((HERE / "platform").glob("*.py"))
    maintained += list((HERE / "platform").glob("*.sh")) + list(HERE.glob("*.md"))
    maintained += list((HERE / "platform").glob("*.md"))
    result = {
        "schema": "ferriton-migration-audit-r14-r15@1", "passed": True,
        "scope": "Current Windows build/installation; maintained ARM contract inventory; prepared platform CI",
        "workspace_tests": checks["workspace"]["tests"]["passed_tests"],
        "backend_configurations": 8, "affected_llvm_exact_cases": 1481,
        "affected_llvm_gate_checks": len(gate["checks"]),
        "affected_llvm_strict_gate_passed": bool(strict_gate["passed"]),
        "sdk_archive_sha256": sdk["archive_sha256"], "sdk_backend_runtime_executed": sdk["backend_runtime_executed"],
        "historical_evidence_files_unchanged": len(baseline["files"]),
        "historical_evidence_baseline_sha256": digest(HERE / "historical-baseline.json"),
        "inventory_denominators": contracts["denominators"],
        "contract_validator_tests": int(match[1]),
        "platforms": {"Windows x64 MSVC": "passed on current configured host",
                      "Linux x64": "CI prepared; execution pending",
                      "macOS ARM64": "CI prepared; execution pending"},
        "all_delivery_targets_validated": False, "all_original_apis_proven_equivalent": False,
        "complete_historical_native_corpora_rerun": False, "new_performance_claim": False,
        "receipts": {name: {"path": path.relative_to(ROOT).as_posix(), "sha256": digest(path)}
                     for name, path in files.items()},
        "maintained_files_sha256": {path.relative_to(ROOT).as_posix(): digest(path) for path in sorted(set(maintained))},
        "verifier_sha256": digest(Path(__file__)),
    }
    (HERE / "validation.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({key: result[key] for key in ("passed", "workspace_tests", "backend_configurations", "all_delivery_targets_validated")}))


if __name__ == "__main__":
    main()
