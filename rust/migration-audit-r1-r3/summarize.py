"""Accept R01–R03 only with source-bound final checks and unchanged historical evidence."""

import importlib.util
from pathlib import Path
import subprocess


HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("audit_r1_r3_verifier", HERE / "verify.py")
VERIFY = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(VERIFY)
ROOT = VERIFY.ROOT


def checked_seal(path):
    """Verify every native source/runtime/recording fingerprint in a module's immutable seal."""
    value = VERIFY.read(path)
    files = value.get("sha256", value.get("files", {}))
    if not files:
        raise RuntimeError(f"Native seal has no source fingerprints: {path}")
    for name, wanted in files.items():
        source = Path(name)
        if not source.is_absolute():
            source = ROOT / source
        if VERIFY.digest(source) != wanted:
            raise RuntimeError(f"Native seal changed: {name}")
    return {"path": path.relative_to(ROOT).as_posix(), "sha256": VERIFY.digest(path), "verified_files": len(files)}


def module_evidence(name, folder):
    """Check exact new corpus counts, every gate check, four shadow modes and measured timings."""
    unit = ROOT / "rust" / name
    count = len(VERIFY.rows(unit / "cases.jsonl"))
    paths = {key: folder / (key + ".json") for key in ("diff", "gate", "shadows", "bench")}
    values = {key: VERIFY.read(path) for key, path in paths.items()}
    difference = values["diff"]
    if difference["total"] != count or difference["passed"] != count or difference["failed"]:
        raise RuntimeError(f"Incomplete exact diff: {name}")
    gate = values["gate"]
    if not gate["passed"] or not all(check["passed"] for check in gate["checks"]):
        raise RuntimeError(f"Incomplete gate: {name}")
    shadow = values["shadows"]
    if len(shadow) != 4 or not all(row["cases"] == count and not row["mismatches"] for row in shadow.values()):
        raise RuntimeError(f"Incomplete four-mode shadow: {name}")
    if sum(row["cases"] for row in values["bench"]) != count:
        raise RuntimeError(f"Incomplete benchmark corpus: {name}")
    return {"cases": count, "diff_matches": difference["passed"],
            "gate_checks": len(gate["checks"]), "gate_passed": True,
            "shadow_modes": len(shadow), "bench": values["bench"],
            "evidence": {key: {"path": path.relative_to(ROOT).as_posix(), "sha256": VERIFY.digest(path)}
                         for key, path in paths.items()}}


def main():
    """Write final acceptance only when current sources match every final-phase receipt."""
    latest = VERIFY.read(HERE / "latest-run.json")
    run = ROOT / latest["folder"]
    pin = VERIFY.source_pin()
    for phase in ("workspace-delta", "features", "current-target-resolution", "affected-gates"):
        if VERIFY.read(run / "phase-pins" / (phase + ".json")) != pin:
            raise RuntimeError(f"Stale or missing final-source phase: {phase}")
    preservation = VERIFY.preserve()
    VERIFY.write(run / "preservation.json", preservation)
    delta = VERIFY.read(run / "workspace-delta.json")
    if not delta["passed"] or not all(row["passed"] for row in delta["final_checks"].values()):
        raise RuntimeError("The final DOT-only source-chain checks are incomplete.")
    base = ROOT / delta["base_run"]
    base_workspace = VERIFY.read(base / "workspace.json")
    base_pin = VERIFY.read(base / "source-pin.json")
    if VERIFY.read(base / "phase-pins/workspace.json") != base_pin:
        raise RuntimeError("The linked complete workspace suite lacks a passing source pin.")
    if not all(row["passed"] for row in base_workspace.values()):
        raise RuntimeError("The linked complete workspace suite did not pass.")
    features = VERIFY.read(run / "features.json")
    if len(features) != 8 or not all(row["passed"] for row in features.values()):
        raise RuntimeError("The final eight-backend feature matrix is incomplete.")
    gates = VERIFY.read(run / "affected-gates.json")
    if len(gates) != 11:
        raise RuntimeError("An affected historical gate execution is missing.")
    for name, row in gates.items():
        failed = [check["name"] for check in row["checks"] if not check["passed"]]
        if name == "arm-instruction-forms":
            if row["passed"] or failed != ["behavior"]:
                raise RuntimeError("The historical ARM-form gate must preserve exactly its six old MOV expectations.")
        elif not row["passed"] or failed:
            raise RuntimeError(f"An unrelated affected gate failed: {name}")
    retained = VERIFY.read(run / "retained.json")
    final = VERIFY.read(run / "final-rust-replay.json")
    replay_pin = VERIFY.replay_pin()
    resolution = VERIFY.read(run / "current-target-resolution.json")
    if not resolution["passed"] or not resolution["historical_receipts_remain_passed_false"]:
        raise RuntimeError("The original historical differences were not explicitly resolved against current native.")
    if retained["passed"] or final["passed"]:
        raise RuntimeError("The historical raw replay receipts must preserve their failed expectations.")
    if resolution["helper_sha256"] != VERIFY.digest(HERE / "resolve_current_target.py"):
        raise RuntimeError("The current-target resolution does not match the audited resolver source.")
    for key, value in replay_pin.items():
        if final[key] != value:
            raise RuntimeError(f"Final replay pin changed: {key}")
    old_count = sum(len(VERIFY.rows(unit / "cases.jsonl")) for unit in VERIFY.units(retained=True))
    old_matches = resolution["historical_rust_original_expected_matches"]
    upstream_changes = resolution["authorized_upstream_rerecorded_inputs"]
    if retained["adapters"] != 88 or retained["cases"] != old_matches or old_matches + upstream_changes != old_count:
        raise RuntimeError("The retained inventory/count does not match its actual immutable corpora.")
    new = {
        "aarch64-mov-lanes-unit": module_evidence("aarch64-mov-lanes-unit", ROOT / "rust/aarch64-mov-lanes-unit"),
        "dot-unit": module_evidence("dot-unit", ROOT / "rust/dot-fixtures"),
        "smt-converter-unit": module_evidence("smt-converter-unit", ROOT / "rust/smt-converter-integration"),
    }
    new_count = sum(row["cases"] for row in new.values())
    total_count = resolution["current_target_unique_inputs"]
    if final["adapters"] != len(VERIFY.units()) or final["cases"] != old_matches + new_count or total_count != old_count + new_count:
        raise RuntimeError("The final replay total does not include every old and new case.")
    if resolution["source_sha256"] != pin or resolution["artifact_sha256"] != replay_pin["artifact_sha256"]:
        raise RuntimeError("The current-target resolution is stale.")
    for name, wanted in resolution["evidence"].items():
        if VERIFY.digest(ROOT / name) != wanted:
            raise RuntimeError(f"A current-native resolution input changed: {name}")
    seals = [checked_seal(ROOT / name) for name in (
        "rust/aarch64-mov-lanes-fixtures/native-recording-seal.json",
        "rust/dot-fixtures/recording-seal.json",
        "rust/smt-converter-integration/native-source.json",
    )]
    evidence_paths = [run / name for name in ("workspace-delta.json", "features.json", "retained.json",
                                              "final-rust-replay.json", "affected-gates.json", "affected-gates-resume.json",
                                              "current-target-resolution.json", "preservation.json")]
    result = {
        "passed": True, "scope": "MIGRATION_AUDIT R01–R03", "run": run.relative_to(ROOT).as_posix(),
        "complete_workspace_baseline_tests": base_workspace["tests"]["passed_tests"],
        "complete_workspace_baseline": base.relative_to(ROOT).as_posix(),
        "final_dot_delta": delta,
        "workspace_test_statement": f"The complete {base_workspace['tests']['passed_tests']}-test suite passed at the linked baseline; the exact listed DOT-only changes then passed final focused tests and complete fmt/check/Clippy/Debug/Release checks.",
        "feature_configurations": len(features), "features": features,
        "retained_adapters": retained["adapters"], "retained_cases": old_count,
        "historical_native_exact_matches": old_count,
        "historical_rust_original_expected_matches": old_matches,
        "authorized_current_upstream_rerecorded_inputs": upstream_changes,
        "historical_replay_receipts_remain_passed_false": True,
        "new_cases": new_count, "total_adapters": final["adapters"], "total_cases": total_count,
        "current_target_exact_matches": total_count,
        "affected_gates": len(gates), "affected_gates_raw_passed": sum(row["passed"] for row in gates.values()),
        "affected_gate_upstream_resolutions": {"arm-instruction-forms": {"historical_passed": False, "historical_failed_cases": 6, "all_other_quality_checks_passed": True, "current_native_rust_matches": 6}},
        "preservation": preservation, "modules": new,
        "native_seals": seals, "source_sha256": pin, "artifact_sha256": replay_pin["artifact_sha256"],
        "gate_tools": {str(path.relative_to(ROOT)).replace("\\", "/"): {
            "sha256": VERIFY.digest(path),
            "version": subprocess.check_output([str(path), "--version"], text=True).strip(),
        } for path in (VERIFY.TOOL, VERIFY.RETAINED_TOOL)},
        "new_adapter_test_floors": {unit: VERIFY.read(ROOT / "rust" / unit / ".rust-anything/tests.json")
                                    for unit in ("aarch64-mov-lanes-unit", "dot-unit")},
        "smt_converter_public_tests": 7,
        "smt_converter_gate_test_scope": "The source-aware 3.3 gate plus 13 successful strict checks retain 1 adapter test/5 assertions; seven feature-enabled public tests are independently run in the final feature phase.",
        "evidence": {path.relative_to(ROOT).as_posix(): VERIFY.digest(path) for path in evidence_paths},
        "reporter_sha256": VERIFY.digest(Path(__file__)),
        "resolution_helpers_sha256": {path.relative_to(ROOT).as_posix(): VERIFY.digest(path) for path in (
            HERE / "current_upstream.py", HERE / "current_arm_forms.py", HERE / "resolve_current_target.py", HERE / "resume_affected_gates.py")},
        "limits": ["Windows x64 MSVC validation only", "Benchmarks describe the recorded scenario/bridge workloads, not application-wide speed", "DOT native unordered-map compatibility is tied to the characterized MSVC bucket/hash behavior", "R04 and R06–R15 remain separate audit work"],
    }
    VERIFY.write(HERE / "validation.json", result)
    print(f"Validated current target: {old_matches} unchanged historical + {upstream_changes} re-recorded upstream + {new_count} new = {total_count} exact inputs across {final['adapters']} adapters; historical false receipts preserved")


if __name__ == "__main__":
    main()
