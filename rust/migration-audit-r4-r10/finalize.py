"""Seal the completed audit only after every independent acceptance receipt passes."""

import hashlib
import importlib.util
import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def main():
    """Check final source identity, exact behavior, gates, preservation and workspace results."""
    spec = importlib.util.spec_from_file_location("audit_final", HERE / "verify.py")
    audit = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(audit)
    read = audit.read
    pin = audit.source_pin()
    target = read(HERE / "current-target-resolution.json")
    assert target["passed"]
    assert all(audit.digest(ROOT / name) == wanted for name, wanted in target["source_sha256"].items())
    latest = read(HERE / "latest-new.json")
    new = read(ROOT / latest["folder"] / "summary.json")
    assert new["passed"]
    assert all(audit.digest(ROOT / name) == wanted for name, wanted in new["source_sha256"].items())
    workspace = read(HERE / "workspace/accepted.json")
    features = read(HERE / "features/accepted.json")
    for receipt in (workspace, features):
        assert receipt["passed"]
        assert all(audit.digest(ROOT / name) == wanted for name, wanted in receipt["source_sha256"].items())
    affected = read(HERE / "affected-gates/validation.json")
    assert affected["passed"]
    affected_pin = read(HERE / "affected-gates/source-pin.json")
    assert all(audit.digest(ROOT / name) == wanted for name, wanted in affected_pin.items())
    modules = {}
    for name, folder in (
        ("R04", "ast-lowlevel-fixtures"), ("R06", "decoder-alignment"),
        ("R07-R08", "lifetime-audit-fixtures"), ("R09", "value-container-fixtures"),
        ("R10", "metadata-bytes-fixtures"),
    ):
        path = ROOT / "rust" / folder
        gate = read(path / "gate.json")
        assert gate["passed"] and all(check["passed"] for check in gate["checks"])
        diff = read(path / "diff.json")
        assert diff["failed"] == 0
        shadow = read(path / "shadows.json")
        assert len(shadow) == 4
        for value in shadow.values():
            # The lifetime observer retains the shadow runner's nested stats.
            stats = value["stats"] if "stats" in value else value
            assert value["cases"] == diff["total"] and stats["mismatches"] == 0
        modules[name] = dict(cases=diff["total"], gate_checks=len(gate["checks"]),
                             bench=read(path / "bench.json"), shadows=shadow)
    protection = audit.preserve()
    audit.write(HERE / "preservation.json", protection)
    workspace_checks = read(HERE / "workspace/workspace.json")
    feature_checks = read(HERE / "features/features.json")
    cases = sum(value["cases"] for value in modules.values())
    value = dict(
        passed=True, scope="MIGRATION_AUDIT R04-R10; R05 previously complete",
        retained_adapters=91, new_adapters=5, total_adapters=96,
        retained_cases=target["current_target_exact_matches"], new_cases=cases,
        total_case_replays=target["current_target_exact_matches"] + cases,
        modules=modules, workspace=workspace_checks, features=feature_checks,
        affected_gates=affected, preservation=protection,
        retained_resolution="rust/migration-audit-r4-r10/current-target-resolution.json",
        new_replay=latest["folder"], source_sha256=pin,
        contracts="rust/migration-audit-r4-r10/CONTRACTS.md",
        limits="Native/Rust callback capture, donor and leaked-engine lifetimes differ; raw Vec and cross-process pointer-order boundaries remain explicit.",
    )
    value["run_id"] = hashlib.sha256(json.dumps(pin, sort_keys=True).encode()).hexdigest()
    audit.write(HERE / "validation.json", value)
    print(f"Accepted {cases} new and {value['retained_cases']} retained cases; {value['total_case_replays']} total", flush=True)


if __name__ == "__main__":
    main()
