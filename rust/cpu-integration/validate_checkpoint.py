"""Audit the plain CPU targets, retained proof and pinned native oracle."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
UNITS = {"aarch64": 201, "arm32": 802, "arm-operands": 1815}


def read(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(command, **kwargs):
    result = subprocess.run(command, cwd=REPO, capture_output=True, text=True,
                            encoding="utf-8", errors="replace", **kwargs)
    assert result.returncode == 0, (command, result.stdout, result.stderr)
    return result


def workspace_checks():
    checks = []
    for name, arguments in (
        ("fmt", ["fmt", "--all", "--", "--check"]),
        ("clippy", ["clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"]),
        ("test", ["test", "--workspace", "--locked"]),
        ("release-build", ["build", "--release", "--workspace", "--locked"]),
        ("consumer-build", ["build", "-p", "ferriton-aarch64-core", "--example", "both_cpus", "--release", "--locked"]),
    ):
        command = ["cargo", *arguments]
        result = run(command)
        output = result.stdout + result.stderr
        log = HERE / f"workspace-{name}.log"
        log.write_text(output, encoding="utf-8")
        row = {"name": name, "passed": True, "command": command, "log": log.name}
        if name == "test":
            row["passed_tests"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed;", output)))
        checks.append(row)
        print(f"workspace {name}: passed", flush=True)
    # Exercise the linked release binary outside the repository, without Python settings.
    executable = REPO / "target/release/examples/both_cpus.exe"
    env = os.environ.copy()
    for name in ("PYTHONPATH", "PYTHONHOME"):
        env.pop(name, None)
    with tempfile.TemporaryDirectory(prefix="ferriton-cpu-consumer-") as directory:
        result = subprocess.run([str(executable)], cwd=directory, env=env,
                                capture_output=True, text=True, check=True)
    expected = "AArch64 x0=64: nop; ARM32 r0=32: nop; Thumb: nop"
    assert result.stdout.strip() == expected, result
    checks.append({"name": "consumer-run", "passed": True, "working_directory": "empty temporary directory",
                   "stdout": result.stdout.strip(), "executable_sha256": digest(executable)})
    (HERE / "workspace-checks.json").write_text(json.dumps(checks, indent=2) + "\n", encoding="utf-8")
    print(expected, flush=True)


def dependencies():
    metadata = json.loads(run(["cargo", "metadata", "--locked", "--format-version", "1"]).stdout)
    packages = {row["id"]: row for row in metadata["packages"]}
    nodes = {row["id"]: row for row in metadata["resolve"]["nodes"]}
    report = {}
    for name, unit in (("ferriton-aarch64-core", "aarch64"), ("ferriton-arm32-core", "arm32")):
        package = next(row for row in packages.values() if row["name"] == name)
        target = next(row for row in package["targets"] if "lib" in row["kind"])
        assert Path(target["src_path"]).resolve() == REPO / f"rust/{unit}-unit/src/port.rs"
        assert target["crate_types"] == ["lib"]
        seen, pending = set(), [package["id"]]
        while pending:
            key = pending.pop()
            if key in seen:
                continue
            seen.add(key)
            pending.extend(row["pkg"] for row in nodes[key]["deps"])
        names = sorted(packages[key]["name"] for key in seen)
        assert not any("pyo3" in value or value in (
            "ferriton-aarch64", "ferriton-arm32", "ferriton-arm-operands", "triton"
        ) for value in names), names
        report[name] = {"source": f"rust/{unit}-unit/src/port.rs", "crate_types": target["crate_types"],
                        "dependency_closure_including_dev": names, "python_dependency": False}
    (HERE / "dependency-audit.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    return report


def native_probes():
    probe = REPO / "rust/oracle-native/cpu-probe-build/Release/cpu_probe.exe"
    cases = read(REPO / "rust/arm32-unit/native-cases.json")
    for case in cases:
        command = [str(probe), "--arm32-decode", "thumb" if case["thumb"] else "arm",
                   case["address"], case["code"]]
        for _ in range(2):
            assert json.loads(run(command).stdout) == case["expected"], case
    basic = run([str(probe)]).stdout
    report = {"passed": True, "cases": len(cases), "runs_per_case": 2,
              "cpu_probe_passed": True, "cpu_probe_stdout": basic,
              "probe_sha256": digest(probe), "recordings_modified": False}
    (HERE / "native-probes.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    return report


def shadow_checks():
    rows = []
    for unit in UNITS:
        for mode in ("old", "shadow", "new", "kill-switch"):
            env = os.environ.copy()
            env["PYTHONUTF8"] = "1"
            for name in UNITS:
                env.pop("RUST_ANYTHING_UNIT_FERRITON_" + name.upper().replace("-", "_"), None)
            env["RUST_ANYTHING_MODE"] = "new" if mode == "kill-switch" else mode
            if mode == "kill-switch":
                env["RUST_ANYTHING_UNIT_FERRITON_" + unit.upper().replace("-", "_")] = "original"
            result = run([sys.executable, "rust/decoder-properties/check_shadows.py",
                          "--unit", unit, "--mode", mode], env=env, timeout=120)
            rows.append(json.loads(result.stdout))
        print(f"{unit}: all four full-corpus shadow modes passed", flush=True)
    (HERE / "shadow-result.json").write_text(
        json.dumps({"checks": rows, "passed": True}, indent=2) + "\n", encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run-workspace", action="store_true")
    parser.add_argument("--run-shadows", action="store_true")
    args = parser.parse_args()
    if args.run_workspace:
        workspace_checks()
    if args.run_shadows:
        shadow_checks()
    assert run(["git", "-C", str(ORIGINAL), "rev-parse", "HEAD"]).stdout.strip() == PIN
    assert not run(["git", "-C", str(ORIGINAL), "status", "--porcelain"]).stdout.strip()
    sources = read(REPO / "rust/source-lock.json")
    for name, expected in sources.items():
        assert digest(ORIGINAL / name) == expected, name
    baseline = read(HERE / "baseline.json")["sha256"]
    retained = {name: expected for name, expected in baseline.items() if name not in ("Cargo.toml", "Cargo.lock")}
    for name, expected in retained.items():
        assert digest(REPO / name) == expected, name
    # The only lockfile additions must be the two local packages, byte for byte.
    lock = (REPO / "Cargo.lock").read_bytes().decode()
    for name in ("ferriton-aarch64-core", "ferriton-arm32-core"):
        lock = re.sub(r'\[\[package\]\]\r?\nname = "' + name + r'"\r?\n.*?(?=\[\[package\]\]|\Z)',
                      "", lock, flags=re.S)
    assert hashlib.sha256(lock.encode()).hexdigest() == baseline["Cargo.lock"]
    gates, diffs, benchmarks = {}, {}, {}
    for unit, count in UNITS.items():
        gate = read(HERE / f"gate-{unit}.json")
        assert gate["passed"] and len(gate["checks"]) == 12 and all(row["passed"] for row in gate["checks"])
        gates[unit] = {"passed": True, "checks_passed": 12, "report": f"gate-{unit}.json"}
        diff = read(HERE / f"diff-{unit}.json")
        assert diff["passed"] == diff["total"] == count and diff["failed"] == 0
        diffs[unit] = {"passed": count, "total": count, "report": f"diff-{unit}.json"}
        benchmarks[unit] = read(HERE / f"bench-{unit}.json")
    shadow = read(HERE / "shadow-result.json")
    assert shadow["passed"] and len(shadow["checks"]) == 12
    for unit, count in UNITS.items():
        rows = [row for row in shadow["checks"] if row["unit"] == unit]
        assert {row["mode"] for row in rows} == {"old", "shadow", "new", "kill-switch"}
        assert all(row["cases"] == count and row["mismatches"] == 0 for row in rows)
    checks = read(HERE / "workspace-checks.json")
    assert len(checks) == 6 and all(row["passed"] for row in checks)
    tests = next(row["passed_tests"] for row in checks if row["name"] == "test")
    assert tests == 48, tests
    mapping = read(HERE / "port-map.json")
    assert len(mapping["ports"]) == 6 and not mapping["not_ported"]
    assert not any(row.get("changed_upstream") for row in mapping["ports"])
    report = {
        "date": "2026-11-21", "checkpoint": "plain ARM CPU library integration", "decision": "ADR-009",
        "oracle_commit": PIN, "original_worktree_clean": True,
        "source_fingerprints_matched": len(sources), "retained_prior_sha256": retained,
        "prior_corpora_unchanged": sum(name.endswith("cases.jsonl") for name in retained),
        "new_registry_dependencies": [], "prior_lockfile_packages_unchanged": True,
        "gates": gates, "diff": diffs, "workspace_tests": tests, "new_consumer_tests": 5,
        "workspace_checks": checks, "dependency_audit": dependencies(), "native_probes": native_probes(),
        "shadow": shadow, "benchmarks": benchmarks,
        "benchmark_scope": "JSON/Python/native characterization scenarios, not direct CPU primitive timings or before/after integration speed.",
        "generated_bindings_modified": False, "prior_implementations_modified": False,
        "known_differences": [], "float_tolerance_changes": False,
        "limits": [
            "Plain targets retain existing distinct Register wrappers and JSON disassembly/scenario transport.",
            "Capstone uses C; no Python or original runtime dependency does not mean all dependencies are Rust.",
            "Rust Capstone 5.0.6 versus oracle 5.0.7; finite corpora establish tested behavior only.",
            "Shared typed operands, AST/engines, callbacks and instruction execution remain open.",
            "Release consumer tested on the current Windows host only.",
        ],
        "artifact_sha256": {name: digest(REPO / name) for name in (
            "Cargo.toml", "Cargo.lock", "rust/aarch64-core/Cargo.toml", "rust/arm32-core/Cargo.toml",
            "rust/aarch64-core/tests/both_cpus.rs", "rust/aarch64-core/examples/both_cpus.rs")},
    }
    (HERE / "validation.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    print(json.dumps({key: report[key] for key in (
        "gates", "diff", "workspace_tests", "source_fingerprints_matched", "prior_corpora_unchanged")}, indent=2))


if __name__ == "__main__":
    main()
