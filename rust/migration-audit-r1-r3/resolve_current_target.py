"""Resolve authorized upstream MOV changes without rewriting historical expectations or receipts."""

import importlib.util
import json
from pathlib import Path


HERE = Path(__file__).resolve().parent
SPEC = importlib.util.spec_from_file_location("audit_resolution_verifier", HERE / "verify.py")
VERIFY = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(VERIFY)
ROOT = VERIFY.ROOT


def checked_files(seal):
    """Require every current-native source/runtime/input/output fingerprint to remain exact."""
    for name, wanted in seal["files"].items():
        path = Path(name)
        if not path.is_absolute():
            path = ROOT / path
        if VERIFY.digest(path) != wanted:
            raise RuntimeError(f"Current-native supplement fingerprint changed: {name}")


def main():
    """Accept every final input only after independently recording all 168 changed expectations."""
    latest = VERIFY.read(HERE / "latest-run.json")
    run = ROOT / latest["folder"]
    pin = VERIFY.replay_pin()
    raw = VERIFY.read(run / "final-rust-replay.json")
    replay_pin = VERIFY.read(run / "replays/source-pin.json")
    if any(raw[key] != value or replay_pin[key] != value for key, value in pin.items()):
        raise RuntimeError("The completed fresh replay is stale against final production/recordings/artifacts.")
    retained = VERIFY.read(run / "retained.json")
    old_native = old_matches = total_inputs = new_matches = 0
    differences = {}
    for unit in VERIFY.units():
        row = VERIFY.read(run / "replays" / (unit.name + ".json"))
        count = len(VERIFY.rows(unit / "cases.jsonl"))
        if row["run_id"] != pin["run_id"] or row["native"] != count or row["total"] != count:
            raise RuntimeError(f"Incomplete or stale independent replay: {unit.name}")
        total_inputs += count
        if unit.name in VERIFY.NEW_UNITS:
            if row["rust_failed"] or row["rust"] != count:
                raise RuntimeError(f"A newly migrated unit has an unresolved difference: {unit.name}")
            new_matches += count
        else:
            old_native += count
            old_matches += row["rust"]
            if row["rust_failed"]:
                differences[unit.name] = row["rust_failed"]
    if differences != {"aarch64-simd-unit": 162, "arm-instruction-forms-unit": 6}:
        raise RuntimeError(f"A difference outside authorized MOV upstream changes remains: {differences}")
    resolved = 0
    supplements = {}
    evidence_paths = []
    for name, count in differences.items():
        seal_path = run / "current-upstream" / (name + ".json")
        seal = VERIFY.read(seal_path)
        checked_files(seal)
        conflicts_path = run / "conflicts" / (name + ".json")
        conflicts = VERIFY.read(conflicts_path)
        supplement_path = run / "current-upstream" / (name + ".jsonl")
        supplement = VERIFY.rows(supplement_path)
        by_index = {row["historical_index"]: row for row in supplement}
        if not seal["passed"] or seal["native_repeats"] != 2 or seal["current_native_matches"] != count or len(by_index) != count:
            raise RuntimeError(f"Incomplete repeated current-native supplement: {name}")
        if set(by_index) != {row["index"] for row in conflicts["mismatches"]}:
            raise RuntimeError(f"The current supplement omits or adds conflict inputs: {name}")
        original = VERIFY.rows(ROOT / "rust" / name / "cases.jsonl")
        fixture_name = "aarch64-simd-fixtures" if name == "aarch64-simd-unit" else "arm-instruction-forms-fixtures"
        programs = VERIFY.read(ROOT / "rust" / fixture_name / "programs.json")
        allowed_programs = ({160: "221c184e", 161: "221c144e", 162: "223c076e"}
                            if name == "aarch64-simd-unit" else
                            {1283: "221c184e", 1284: "221c144e", 1285: "223c076e"})
        program_counts = {index: 0 for index in allowed_programs}
        for row in conflicts["mismatches"]:
            current = by_index[row["index"]]
            historical = original[row["index"] - 1]
            if current["fn"] != historical["fn"] or current["args"] != historical["args"]:
                raise RuntimeError(f"A supplement changed input identity: {name}/{row['index']}")
            if {"ok": historical["ok"]} != row["expected"] or {"ok": current["ok"]} != row["actual"] or current["ok"] == historical["ok"]:
                raise RuntimeError(f"A supplement is a waiver rather than exact changed-native behavior: {name}/{row['index']}")
            request = json.loads(historical["args"][0])
            index = request["program"]
            if index not in allowed_programs:
                raise RuntimeError(f"A changed input is outside the three native MOV-lane regressions: {name}/{index}")
            program = programs[index]
            if name == "aarch64-simd-unit":
                if len(program["blocks"]) != 1 or program["blocks"][0]["code"] != [allowed_programs[index]]:
                    raise RuntimeError("The recorded SIMD program is not the exact source-derived MOV lane opcode.")
            elif (program["arch"] != "aarch64" or program["native_id"] != 50 or "prepared" in program
                  or program["code"] != [allowed_programs[index]] or request["entry"] != 0 or request["hook"] != 0
                  or (request["seed"], request["mode"]) not in {(0, 0), (7, 2)}):
                raise RuntimeError("The ARM-form change is outside the exact decoded native MOV cases.")
            program_counts[index] += 1
        if set(program_counts.values()) != ({54} if name == "aarch64-simd-unit" else {2}):
            raise RuntimeError("The source-derived three-program conflict distribution changed.")
        if name == "aarch64-simd-unit":
            total = len(original)
            if seal["full_current_native_rust_matches"] != total or seal["unchanged_current_native_matches_old_expected"] != total - count:
                raise RuntimeError("The complete SIMD unit was not independently replayed against current native.")
        resolved += count
        supplements[name] = {"historical_expected_conflicts": count, "current_native_exact_matches": count,
                             "native_repeats": 2, "seal": seal_path.relative_to(ROOT).as_posix(),
                             "opcode_input_counts": {allowed_programs[index]: count for index, count in program_counts.items()},
                             "full_current_unit_replayed": name == "aarch64-simd-unit"}
        evidence_paths.extend((seal_path, supplement_path, conflicts_path))
    if old_matches + resolved != old_native or raw["cases"] != old_matches + new_matches:
        raise RuntimeError("Historical, current-native and new-input counts do not reconcile.")
    # Preserve the intentionally false historical results. This new receipt states
    # a different target and binds its exact substituted native results explicitly.
    result = {"passed": True, "target": "Current upstream MOV semantics plus preserved pinned contracts for unaffected inputs",
              "historical_native_matches": old_native, "historical_rust_original_expected_matches": old_matches,
              "historical_rust_original_expected_disagreements": resolved,
              "authorized_upstream_rerecorded_inputs": resolved, "new_input_cases": new_matches,
              "current_target_unique_inputs": total_inputs, "current_target_exact_matches": old_matches + resolved + new_matches,
              "adapters": len(VERIFY.units()), "historical_receipts_remain_passed_false": not retained["passed"] and not raw["passed"],
              "supplements": supplements, "source_sha256": pin["source_sha256"],
              "artifact_sha256": pin["artifact_sha256"], "run_id": pin["run_id"],
              "evidence": {path.relative_to(ROOT).as_posix(): VERIFY.digest(path) for path in evidence_paths},
              "helper_sha256": VERIFY.digest(Path(__file__)),
              "note": "No old case, historical expectation, tolerance or known-difference waiver was edited. Re-recorded cases retain the same fn/args/index and exactly match both current native and rebuilt Rust; they do not add unique inputs."}
    VERIFY.write(run / "current-target-resolution.json", result)
    VERIFY.write(run / "phase-pins/current-target-resolution.json", VERIFY.source_pin())
    print(f"Resolved {resolved} authorized MOV upstream changes: {old_matches} original matches + {resolved} current-native matches + {new_matches} new = {total_inputs} unique exact current-target inputs")


if __name__ == "__main__":
    main()
