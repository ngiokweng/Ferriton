"""Verify ADR-029; --checks all refreshes gates, diffs and runtime evidence.

Default audits saved reports, repeats frozen native cases and checks preservation.
"""
import argparse
from collections import Counter
import difflib
import hashlib
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import tomllib
import zipfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
PLANNING = REPO / "rust/instruction-planning"
TOOL = REPO.parent / "rust-anything/target/debug/rust-anything.exe"
UNITS = {"instruction": 1245, "path-constraint": 891, "ast-foundation": 879,
         "ast-bitvector": 3227, "ast-transform": 2081, "ast-predicate": 1554,
         "ast-statement": 994, "ast-array": 166, "numeric": 3409}
CONSUMER = HERE / "consumer/Cargo.toml"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(name, value):
    (HERE / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def run(name, args, *, cwd=REPO, json_output=False):
    print(name, flush=True)
    result = subprocess.run(list(map(str, args)), cwd=cwd, capture_output=True,
                            text=True, encoding="utf-8", timeout=1200)
    log = HERE / (name + ".log")
    log.write_text(result.stdout + result.stderr, encoding="utf-8")
    receipts_path = HERE / "commands.json"
    receipts = json.loads(receipts_path.read_text(encoding="utf-8")) if receipts_path.exists() else {}
    receipts[name] = {"args": list(map(str, args)), "cwd": str(cwd), "exit_code": result.returncode,
                      "log_sha256": digest(log)}
    save("commands.json", receipts)
    if json_output and result.stdout.strip():
        save(name + ".json", json.loads(result.stdout))
    assert result.returncode == 0, (name, result.stdout[-6000:], result.stderr[-3000:])
    return result.stdout


def checks(scope):
    selected = UNITS if scope in ("all", "retained") else {"instruction": 1245} if scope == "new" else {}
    for unit in selected:
        if scope == "retained" and unit == "instruction":
            continue
        crate = REPO / f"rust/{unit}-unit"
        run("gate-" + unit, [TOOL, "gate", crate, "--json"], json_output=True)
        run("diff-" + unit, [TOOL, "diff", crate, "--json"], json_output=True)
    if scope in ("all", "new"):
        run("bench", [TOOL, "bench", REPO / "rust/instruction-unit", "--json"], json_output=True)
        run("shadow-generation", [TOOL, "shadow", REPO / "rust/instruction-unit"])
    if scope in ("all", "cargo"):
        run("shadows", [sys.executable, HERE / "check_shadows.py"], json_output=True)
        for prefix, common in (("workspace", ["--workspace"]), ("consumer", ["--manifest-path", CONSUMER])):
            for label, command in (
                ("fmt", ["cargo", "fmt", *(["--all"] if prefix == "workspace" else common), "--", "--check"]),
                ("check", ["cargo", "check", *common, "--locked"]),
                ("clippy", ["cargo", "clippy", *common, "--all-targets", "--locked", "--", "-D", "warnings"]),
                ("tests", ["cargo", "test", *common, "--locked"]),
                ("release", ["cargo", "build", *common, "--release", "--locked"]),
            ):
                run(prefix + "-" + label, command)
        for backend in ("native", "rust"):
            run("original-" + backend, [sys.executable, HERE / "original_getters.py", *(["--rust"] if backend == "rust" else [])], json_output=True)


def native():
    original = REPO.parent / "Triton"
    assert run("original-pin", ["git", "-C", original, "rev-parse", "HEAD"]).strip() == "0ff0315021c416995e169334b25eb84f818caaeb"
    assert not run("original-status", ["git", "-C", original, "status", "--porcelain"]).strip()
    locked = json.loads((REPO / "rust/source-lock.json").read_text(encoding="utf-8"))
    for name, expected in locked.items():
        assert digest(original / name) == expected, name
    inventory = json.loads((PLANNING / "source-inventory.json").read_text(encoding="utf-8"))
    for name, expected in inventory["sha256"].items():
        assert digest(original / name) == expected, name
    for name, expected in inventory["native_pair_pointer_comparator_sha256"].items():
        assert digest(Path(name)) == expected, name
    evidence = json.loads((PLANNING / "validation.json").read_text(encoding="utf-8"))
    for name, expected in evidence["artifacts_sha256"].items():
        assert digest(REPO / name) == expected, ("planning evidence changed", name)
    sys.path[:0] = [str(PLANNING), str(REPO / "rust/reference")]
    spec = importlib.util.spec_from_file_location("_instruction_planning_verifier", PLANNING / "verify.py")
    planning = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(planning)
    assert digest(Path(planning._oracle.__file__)) == evidence["oracle_sha256"]
    assert digest(Path(planning._oracle.__file__).parent / "triton.dll") == planning.DLL_SHA
    spec = importlib.util.spec_from_file_location("_instruction_generator_verifier", PLANNING / "generate_native.py")
    generator = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(generator)
    assert (PLANNING / "native-build/instruction.cpp").read_text(encoding="utf-8") == generator.generated_source()
    for row in planning._oracle.source_fingerprints.strip("|").split("|"):
        name, expected = row.split("=")
        assert digest(original / "src/libtriton" / name) == expected, name
    cases = [json.loads(line) for line in (PLANNING / "observations.jsonl").read_text(encoding="utf-8").splitlines()]
    recordings = [json.loads(line) for line in (REPO / "rust/instruction-unit/cases.jsonl").read_text(encoding="utf-8").splitlines()]
    recorded = set()
    for row in recordings:
        try:
            key = json.dumps(json.loads(row["args"][0]), ensure_ascii=False, sort_keys=True, separators=(",", ":"))
        except (TypeError, ValueError):
            continue
        recorded.add((key, row["ok"]))
    errors, operations, kinds = Counter(), 0, set()
    for repetition in range(10):
        for case in cases:
            request = json.dumps(case["request"], ensure_ascii=False, separators=(",", ":"))
            expected = json.dumps(case["actual"], ensure_ascii=False, sort_keys=True, separators=(",", ":"))
            assert planning.scenario(request) == expected, (repetition, case["name"], "native mismatch")
            if repetition == 0:
                key = json.dumps(case["request"], ensure_ascii=False, sort_keys=True, separators=(",", ":"))
                assert (key, expected) in recorded, ("missing recording", case["name"])
                for snapshot in planning.check_case(case, case["actual"]):
                    kinds.update(entry["node"]["type"] for entry in snapshot["reads"] if entry["node"] is not None)
                errors.update(planning.errors_in(case["actual"]))
                operations += len(case["request"]["ops"])
        print(f"native corpus {repetition + 1}/10: {len(cases)} exact", flush=True)
    assert len(cases) == 1003 and operations == 22568 and len(kinds) == 55
    assert dict(errors) == evidence["native_observations"]["native_errors"]
    assert planning.transport_checks() == 27
    assert planning.original_methods() == json.loads((PLANNING / "original-tests.json").read_text(encoding="utf-8"))
    retained = {}
    for unit, count in UNITS.items():
        if unit in ("instruction", "numeric"):
            continue
        rows = [json.loads(line) for line in (REPO / f"rust/{unit}-unit/cases.jsonl").read_text(encoding="utf-8").splitlines()]
        assert len(rows) == count
        for row in rows:
            assert planning.scenario(row["args"][0]) == row["ok"], unit
        retained[unit] = count
    return {"scenarios": 1003, "operations_per_run": operations, "identical_runs_each": 10,
            "ast_kinds": len(kinds), "exact_native_errors": dict(errors), "source_lock_hashes": len(locked),
            "inventory_hashes": len(inventory["sha256"]), "original_clean": True,
            "transport_rejections": 27, "retained_native_cases": retained}


def preservation():
    baseline = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))["sha256"]
    reasons = {
        "Cargo.toml": "Add the single verification facade.",
        "Cargo.lock": "Add one local package; all existing lock packages remain exact.",
        "rust/ast-foundation-unit/src/port.rs": "Add the approved Instruction/OperandWrapper model and tests; complete native array expression formatting uncovered by its immutable recordings.",
        "rust/MAP.md": "Claim and complete ADR-029.",
        "rust/DECISIONS.md": "Record explicit user approval and implementation results.",
        "rust/HANDOFF.md": "Hand off the completed bounded unit.",
        "rust/GLOSSARY.md": "Name the new public types.",
        "rust/PORT_MAP.md": "Refresh the measured sixteen-adapter map.",
    }
    for unit in UNITS:
        if unit != "instruction":
            reasons[f"rust/{unit}-unit/.rust-anything/diff-history.jsonl"] = "Tool-owned bounded replay history; pre-checkpoint bytes are archived."
    changed = {}
    with zipfile.ZipFile(HERE / "before.zip") as archive:
        for name, expected in baseline.items():
            before = archive.read(name)
            assert hashlib.sha256(before).hexdigest() == expected
            after = digest(REPO / name)
            if after != expected:
                assert name in reasons, ("unexpected artifact change", name)
                changed[name] = {"before": expected, "after": after, "reason": reasons[name]}
                if name.endswith("diff-history.jsonl"):
                    old_rows = [json.loads(line) for line in before.decode().splitlines()]
                    new_rows = [json.loads(line) for line in (REPO / name).read_text(encoding="utf-8").splitlines()]
                    overlap = max(n for n in range(min(len(old_rows), len(new_rows)) + 1) if old_rows[len(old_rows) - n:] == new_rows[:n])
                    assert overlap >= min(len(old_rows), len(new_rows)) - 2, name
                    assert all(row["passed"] == row["total"] for row in new_rows[overlap:])
            if name.endswith(("cases.jsonl", "recorded-from.json", "src/lib.rs")):
                assert after == expected, name
        old_lock = tomllib.loads(archive.read("Cargo.lock").decode())
        source = archive.read("rust/ast-foundation-unit/src/port.rs").decode().splitlines(keepends=True)
    current = (REPO / "rust/ast-foundation-unit/src/port.rs").read_text(encoding="utf-8").splitlines(keepends=True)
    (HERE / "production.diff").write_text("".join(difflib.unified_diff(source, current, fromfile="before/port.rs", tofile="after/port.rs")), encoding="utf-8")
    packages = lambda data: {(p["name"], p["version"]): p for p in data["package"]}
    old_packages = packages(old_lock)
    new_packages = packages(tomllib.loads((REPO / "Cargo.lock").read_text(encoding="utf-8")))
    assert all(new_packages[key] == value for key, value in old_packages.items())
    assert set(new_packages) - set(old_packages) == {("ferriton-instruction", "0.1.0")}
    bindings = json.loads((HERE / "generated-bindings.json").read_text(encoding="utf-8"))
    for name, expected in bindings.items():
        assert digest(REPO / "rust/instruction-unit" / name) == expected, name
    assert (HERE / "initial-cases.jsonl").read_bytes() == (REPO / "rust/instruction-unit/cases.jsonl").read_bytes()
    assert (HERE / "initial-recorded-from.json").read_bytes() == (REPO / "rust/instruction-unit/recorded-from.json").read_bytes()
    return {"baseline_artifacts": len(baseline), "unchanged_artifacts": len(baseline) - len(changed),
            "intentional_changes": changed, "archive_sha256": digest(HERE / "before.zip"),
            "existing_lock_packages_unchanged": True, "generated_bindings_unchanged": len(bindings),
            "initial_1245_recordings_unchanged": True}


def audit():
    gates = {}
    for unit, count in UNITS.items():
        gate = json.loads((HERE / f"gate-{unit}.json").read_text(encoding="utf-8"))
        diff = json.loads((HERE / f"diff-{unit}.json").read_text(encoding="utf-8"))
        assert gate["passed"] and len(gate["checks"]) == 12 and all(check["passed"] for check in gate["checks"]), unit
        assert diff["total"] == diff["passed"] == count and diff["failed"] == 0, unit
        gates[unit] = {"gate_checks_passed": 12, "diff_passed": count, "diff_total": count,
                       "size_check": next(c["detail"] for c in gate["checks"] if c["name"] == "size")}
    shadows = json.loads((HERE / "shadows.json").read_text(encoding="utf-8"))
    assert set(shadows) == set(UNITS)
    for unit, modes in shadows.items():
        assert [mode["mode"] for mode in modes] == ["default", "old", "shadow", "new", "kill-switch"]
        assert all(mode["cases"] == UNITS[unit] and mode["mismatches"] == 0 for mode in modes)
        assert all(mode["calls"] == (UNITS[unit] if mode["mode"] in ("default", "shadow") else 0) for mode in modes)
    tool = json.loads((HERE / "tool.json").read_text(encoding="utf-8"))
    assert digest(TOOL) == tool["sha256"]
    receipts = json.loads((HERE / "commands.json").read_text(encoding="utf-8"))
    for name, receipt in receipts.items():
        assert digest(HERE / (name + ".log")) == receipt["log_sha256"], name
    for prefix in ("workspace", "consumer"):
        for check in ("fmt", "check", "clippy", "tests", "release"):
            assert receipts[f"{prefix}-{check}"]["exit_code"] == 0
    for backend in ("native", "rust"):
        report = json.loads((HERE / f"original-{backend}.json").read_text(encoding="utf-8"))
        assert report["runs_per_method"] == 2 and len(report["unchanged_method_bodies"]) == 9
        assert report["malformed_requests_rejected"] == 27
        assert receipts[f"original-{backend}"]["exit_code"] == 0
    tree = run("consumer-tree", ["cargo", "tree", "--manifest-path", CONSUMER, "--locked", "--edges", "normal", "--charset", "ascii"])
    assert not re.search(r"\b(pyo3|serde_json|triton|python)\b", tree)
    executable = HERE / "consumer/target/release/ferriton-instruction-consumer.exe"
    with tempfile.TemporaryDirectory(prefix="ferriton-instruction-") as directory:
        assert "pure Rust Instruction consumer passed" in run("consumer-empty-directory", [executable, "--small-stack"], cwd=directory)
    mapped = json.loads(run("final-map", [TOOL, "map", REPO / "rust/reference", "--crates", REPO / "rust", "--check", "--json"], json_output=True))
    assert len(mapped["ports"]) == 16 and not mapped["not_ported"]
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    (REPO / "rust/PORT_MAP.md").write_text(run("port-map", [TOOL, "map", REPO / "rust/reference", "--crates", REPO / "rust", "--check"]), encoding="utf-8")
    native_report = native()
    preserved = preservation()
    save("native-revalidation.json", native_report)
    save("preservation.json", preserved)
    tests = sum(map(int, re.findall(r"test result: ok\. (\d+) passed;", (HERE / "workspace-tests.log").read_text(encoding="utf-8"))))
    result = {"passed": True, "checkpoint": "ADR-029", "gates_and_diffs": gates, "tool": tool,
              "benchmark": json.loads((HERE / "bench.json").read_text(encoding="utf-8")), "native": native_report,
              "workspace_tests": tests, "shadows": shadows,
              "consumer": {"standalone_workspace": True, "binding_free": True, "tests": 4,
                           "stack_bytes": 262144, "depth": 20000, "deep_release_paths": 6,
                           "release_empty_directory": True},
              "preservation": preserved, "known_differences": [], "float_tolerance": None,
              "accepted_equivalence_boundary": "Native first-key group order and exact membership; within-group raw-pointer order excluded. Native copy Thumb explicitly initialized before comparison.",
              "measured_ports": 16, "changed_upstream": 0, "whole_library_cutover": False}
    artifacts = [REPO / name for name in ("Cargo.toml", "Cargo.lock", "rust/ast-foundation-unit/src/port.rs")]
    for folder in (HERE / "consumer", REPO / "rust/instruction-unit"):
        artifacts.extend(p for p in folder.rglob("*") if p.is_file() and not any(part in ("target", "__pycache__", ".rust-anything") for part in p.parts) and p.suffix not in (".pyd", ".dll"))
    artifacts += list(HERE.glob("*.py")) + [HERE / "production.diff", HERE / "initial-cases.jsonl", HERE / "initial-recorded-from.json"]
    result["artifacts_sha256"] = {p.relative_to(REPO).as_posix(): digest(p) for p in sorted(set(artifacts))}
    reports = list(HERE.glob("*.log")) + list(HERE.glob("gate-*.json")) + list(HERE.glob("diff-*.json"))
    reports += [HERE / name for name in ("bench.json", "shadows.json", "tool.json", "baseline.json", "generated-bindings.json", "original-native.json", "original-rust.json", "commands.json", "native-revalidation.json", "preservation.json")]
    result["reports_sha256"] = {p.relative_to(REPO).as_posix(): digest(p) for p in sorted(set(reports))}
    result["checkpoint_docs_sha256"] = {name: digest(REPO / name) for name in ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md", "rust/instruction-integration/README.md")}
    save("validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "gates_and_diffs", "benchmark", "workspace_tests", "consumer")}, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--checks", choices=("new", "retained", "cargo", "all"))
    parser.add_argument("--checks-only", action="store_true")
    args = parser.parse_args()
    if args.checks:
        checks(args.checks)
    if not args.checks_only:
        audit()
