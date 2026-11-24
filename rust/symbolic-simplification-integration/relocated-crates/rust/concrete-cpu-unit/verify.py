"""Audit the ADR-012 concrete CPU facade checkpoint and its retained evidence."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import tomllib

HERE = Path(__file__).resolve().parent
RUST = HERE.parent
REPO = RUST.parent
ORIGINAL = REPO.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
PREVIOUS = RUST / "concrete-integration/baseline.json"
EVIDENCE = HERE / "evidence"
UNITS = {"aarch64": 201, "arm32": 802, "arm-operands": 1815, "concrete-cpu": 2131}
CHANGED = {
    "Cargo.lock": "Adds the two local concrete CPU packages and their local links.",
    "Cargo.toml": "Adds the concrete CPU packages to the workspace.",
    "rust/aarch64-core/tests/both_cpus.rs": "Exercises native-only decoder fields through the metadata-preserving API.",
    "rust/aarch64-unit/src/port.rs": "Adds operand metadata while retaining the legacy decoder JSON shape.",
    "rust/arm32-unit/src/port.rs": "Adds native decoder metadata and filters it from the legacy scenario API.",
    "rust/oracle-native/cpu_probe/CMakeLists.txt": "Builds the direct native CPU characterization extension.",
}


def read(path):
    return json.loads(Path(path).read_text(encoding="utf-8-sig"))


def sha256(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def run(command, *, cwd=REPO, env=None, timeout=180):
    result = subprocess.run(
        list(map(str, command)), cwd=cwd, env=env, capture_output=True,
        text=True, encoding="utf-8", errors="replace", timeout=timeout,
    )
    if result.returncode:
        raise RuntimeError(f"command failed ({result.returncode}): {command}\n{result.stdout}\n{result.stderr}")
    return result


def save(path, value):
    Path(path).write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def run_gates():
    tool = REPO.parent / "rust-anything/target/debug/rust-anything.exe"
    if not tool.is_file():
        raise FileNotFoundError(f"configured rust-anything executable is missing: {tool}")
    for unit in UNITS:
        result = run([tool, "gate", f"rust/{unit}-unit", "--json"])
        gate = json.loads(result.stdout.lstrip("\ufeff"))
        save(HERE / f"gate-{unit}.json", gate)
        assert gate["passed"] and all(check["passed"] for check in gate["checks"]), unit
        result = run([tool, "diff", f"rust/{unit}-unit", "--json"])
        diff = json.loads(result.stdout.lstrip("\ufeff"))
        save(EVIDENCE / f"diff-{unit}.json", diff)
        assert diff["passed"] == diff["total"] == UNITS[unit] and diff["failed"] == 0, unit
        result = run([tool, "bench", f"rust/{unit}-unit", "--json"])
        bench = json.loads(result.stdout.lstrip("\ufeff"))
        save(EVIDENCE / f"bench-{unit}.json", bench)
        print(f"{unit}: gate, diff and benchmark passed", flush=True)


def run_workspace():
    checks = []
    commands = (
        ("fmt", ["cargo", "fmt", "--all", "--", "--check"]),
        ("clippy", ["cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"]),
        ("test", ["cargo", "test", "--workspace", "--locked"]),
        ("release-build", ["cargo", "build", "--workspace", "--release", "--locked"]),
        ("typed-consumer-build", ["cargo", "build", "-p", "ferriton-concrete-cpu-core", "--example", "typed_cpu", "--release", "--locked"]),
    )
    for name, command in commands:
        result = run(command)
        output = result.stdout + result.stderr
        log = f"workspace-{name}.log"
        (EVIDENCE / log).write_text(output, encoding="utf-8")
        row = {"name": name, "passed": True, "log": log}
        if name == "test":
            row["passed_tests"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed;", output)))
            assert row["passed_tests"] == 64, row["passed_tests"]
        checks.append(row)
        print(f"workspace {name}: passed", flush=True)

    exe = REPO / "target/release/examples/typed_cpu.exe"
    env = os.environ.copy()
    env.pop("PYTHONPATH", None)
    env.pop("PYTHONHOME", None)
    with tempfile.TemporaryDirectory(prefix="ferriton-concrete-cpu-") as directory:
        result = run([exe], cwd=directory, env=env)
    expected = "AArch64 x0=0x1234; ARM32 APSR=0x80000000; Thumb=true"
    assert result.stdout.strip() == expected, result.stdout
    checks.append({"name": "typed-consumer-run", "passed": True, "stdout": expected,
                   "working_directory": "empty temporary directory", "python_environment": "removed"})
    save(EVIDENCE / "workspace-checks.json", checks)


def run_shadows():
    probe = RUST / "oracle-native/cpu-probe-build/Release/cpu_probe.exe"
    native_cases = read(RUST / "arm32-unit/native-cases.json")
    for case in native_cases:
        mode = "thumb" if case["thumb"] else "arm"
        for _ in range(2):
            result = run([probe, "--arm32-decode", mode, case["address"], case["code"]])
            assert json.loads(result.stdout) == case["expected"], case
    base_probe = run([probe])
    save(EVIDENCE / "native-probes.json", {
        "passed": True, "arm32_cases": len(native_cases), "runs_per_case": 2,
        "base_probe_sha256": sha256(probe), "base_probe_stdout": base_probe.stdout.strip(),
    })

    legacy_checks = []
    script = RUST / "decoder-properties/check_shadows.py"
    for unit, count in (("aarch64", 201), ("arm32", 802), ("arm-operands", 1815)):
        for mode in ("old", "shadow", "new", "kill-switch"):
            env = os.environ.copy()
            env["PYTHONUTF8"] = "1"
            for name in ("AARCH64", "ARM32", "ARM_OPERANDS"):
                env.pop("RUST_ANYTHING_UNIT_FERRITON_" + name, None)
            env["RUST_ANYTHING_MODE"] = "new" if mode == "kill-switch" else mode
            if mode == "kill-switch":
                switch = "RUST_ANYTHING_UNIT_FERRITON_" + unit.upper().replace("-", "_")
                env[switch] = "original"
            result = run([sys.executable, script, "--unit", unit, "--mode", mode], env=env)
            row = json.loads(result.stdout)
            assert row["cases"] == count and row["mismatches"] == 0, row
            legacy_checks.append(row)

    legacy_shadow_calls = sum(row["cases"] for row in legacy_checks if row["mode"] == "shadow")
    save(EVIDENCE / "legacy-shadow.json", {
        "passed": True,
        "corpora": {"aarch64": 201, "arm32": 802, "arm-operands": 1815},
        "modes": ["old", "shadow", "new", "kill-switch"],
        "mode_replays": sum(row["cases"] for row in legacy_checks),
        "shadow_comparisons": legacy_shadow_calls,
        "mismatches": 0,
        "checks": legacy_checks,
    })

    env = os.environ.copy()
    env["PYTHONUTF8"] = "1"
    result = run([sys.executable, HERE / "check_shadow.py", "all"], env=env)
    shadow = json.loads(result.stdout)
    assert shadow["passed"] and len(shadow["checks"]) == 4, shadow
    save(EVIDENCE / "shadow-result.json", shadow)
    print("full-corpus shadows: passed", flush=True)


def audit_baseline():
    previous = read(PREVIOUS)["sha256"]
    assert len(previous) == 81
    assert set(CHANGED) <= set(previous)
    changed, retained = {}, 0
    for relative, expected in previous.items():
        path = REPO / relative
        assert path.is_file(), relative
        actual = sha256(path)
        if relative in CHANGED:
            changed[relative] = {"previous_sha256": expected, "current_sha256": actual,
                                 "reason": CHANGED[relative]}
        else:
            assert actual == expected, f"unexpected edit to {relative}"
            retained += 1
    assert len(changed) == 6 and retained == 75
    return {"source_baseline": "rust/concrete-integration/baseline.json",
            "previous_artifacts": len(previous), "unchanged_artifacts": retained,
            "intentionally_changed_artifacts": changed}


def audit_checkpoint_baseline():
    sources = read(EVIDENCE / "baseline.json")["sha256"]
    for relative, expected in sources.items():
        path = REPO / relative
        assert path.is_file() and sha256(path) == expected, relative
    return {"files": len(sources), "manifest": "rust/concrete-cpu-unit/evidence/baseline.json"}


def audit_map():
    tool = REPO.parent / "rust-anything/target/debug/rust-anything.exe"
    run([tool, "map", "rust/reference", "--crates", "rust", "--check"])
    generated = RUST / "reference/rust/PORT_MAP.md"
    published = RUST / "PORT_MAP.md"
    assert sha256(generated) == sha256(published)
    return {"ports": 8, "not_ported": 0, "original_changes": 0,
            "published_sha256": sha256(published)}


def audit_lockfile():
    prior = tomllib.loads((RUST / "value-integration/before/Cargo.lock").read_text(encoding="utf-8"))
    current = tomllib.loads((REPO / "Cargo.lock").read_text(encoding="utf-8"))
    def registry(rows):
        return sorted((p["name"], p["version"], p.get("source"), p.get("checksum"))
                      for p in rows if p.get("source", "").startswith(("registry+", "git+")))
    assert registry(prior["package"]) == registry(current["package"])
    old_local = {(p["name"], p["version"]) for p in prior["package"] if "source" not in p}
    new_local = {(p["name"], p["version"]) for p in current["package"] if "source" not in p}
    added = sorted(new_local - old_local)
    expected = sorted((name, "0.1.0") for name in (
        "ferriton-architecture-values-core", "ferriton-concrete-cpu", "ferriton-concrete-cpu-core"))
    assert added == expected, added
    return {"registry_packages_unchanged": True, "new_local_packages": [name for name, _ in added]}


def audit_native():
    original_head = run(["git", "-C", ORIGINAL, "rev-parse", "HEAD"]).stdout.strip()
    original_status = run(["git", "-C", ORIGINAL, "status", "--porcelain"]).stdout.strip()
    assert original_head == PIN and not original_status, (original_head, original_status)
    inputs = read(HERE / "input-validation.json")
    assert inputs["scenarios"] == 1920 and inputs["runs_per_case"] == 2
    adapter_dir = RUST / "reference"
    sys.path.insert(0, str(adapter_dir))
    import concrete_cpu

    oracle = concrete_cpu._oracle
    fingerprints = dict(row.split("=") for row in oracle.source_fingerprints.strip("|").split("|"))
    assert fingerprints == inputs["native_source_fingerprints"]
    for name, expected in fingerprints.items():
        assert sha256(ORIGINAL / "src/libtriton" / name) == expected, name
    helper = Path(oracle.__file__).resolve()
    helper_hash = sha256(helper)
    assert helper_hash == inputs["helper_sha256"]
    records = [line for line in (HERE / "cases.jsonl").read_text(encoding="utf-8").split("\n") if line]
    assert len(records) == 2131
    config = read(HERE / "rust-anything.json")
    assert config["exports"][0]["name"] == "scenario"
    assert not (HERE / "known-diffs.jsonl").exists()
    return {"original_commit": PIN, "original_worktree_clean": True,
            "native_source_files": len(fingerprints), "native_source_fingerprints": fingerprints,
            "native_oracle_extension": helper.relative_to(REPO).as_posix(),
            "native_oracle_sha256": helper_hash,
            "native_probe_source_sha256": sha256(RUST / "oracle-native/cpu_probe/concrete_cpu.cpp"),
            "cmake_sha256": sha256(RUST / "oracle-native/cpu_probe/CMakeLists.txt"),
            "input_scenarios": inputs["scenarios"], "runs_per_scenario": 2,
            "recorded_cases": len(records), "operation_counts": inputs["operations"],
            "native_error_observations": sum(inputs["errors"].values()),
            "known_differences": 0, "float_tolerance": 0}


def audit_production_dependencies():
    result = run(["cargo", "tree", "--manifest-path", "rust/concrete-cpu-core/Cargo.toml",
                  "--edges", "normal", "--prefix", "none"])
    names = sorted({line.strip().split(" v", 1)[0] for line in result.stdout.splitlines()
                    if line.startswith("ferriton-") or line.startswith("capstone ")
                    or line.startswith("serde") or line.startswith("num-") or line.startswith("hex ")})
    lowered = result.stdout.lower()
    assert "pyo3" not in lowered and "triton" not in lowered and "ferriton-concrete-cpu v" not in lowered
    return {"package": "ferriton-concrete-cpu-core", "python_or_pyo3": False,
            "triton_runtime": False, "normal_dependency_tree": result.stdout.splitlines(),
            "dependencies": names}


def audit_reports():
    gates, diffs, benches = {}, {}, {}
    for unit, count in UNITS.items():
        gate = read(HERE / f"gate-{unit}.json")
        diff = read(EVIDENCE / f"diff-{unit}.json")
        bench_value = read(EVIDENCE / f"bench-{unit}.json")
        if isinstance(bench_value, dict):
            bench_rows = bench_value["rows"]
        else:
            bench_rows = bench_value
        assert gate["passed"] and all(check["passed"] for check in gate["checks"]), unit
        assert diff["passed"] == diff["total"] == count and diff["failed"] == 0, unit
        assert len(bench_rows) == 1 and bench_rows[0]["speedup"] > 0, unit
        gates[unit] = {"passed": True, "checks": len(gate["checks"])}
        diffs[unit] = {"passed": diff["passed"], "total": diff["total"], "failed": diff["failed"]}
        row = bench_rows[0]
        benches[unit] = {"cases": row["cases"], "original_ns": row["original_ns"],
                         "rust_ns": row["rust_ns"], "speedup": row["speedup"]}
    assert benches["concrete-cpu"]["speedup"] < 1.0
    legacy = read(EVIDENCE / "legacy-shadow.json")
    assert legacy["passed"] and legacy["shadow_comparisons"] == 2818 and legacy["mismatches"] == 0
    typed = read(EVIDENCE / "shadow-result.json")
    assert typed["passed"] and sum(c["cases"] for c in typed["checks"]) == 8524
    probes = read(EVIDENCE / "native-probes.json")
    assert probes["passed"] and probes["arm32_cases"] == 8 and probes["runs_per_case"] == 2
    workspace = read(EVIDENCE / "workspace-checks.json")
    assert all(check["passed"] for check in workspace)
    tests = next(check["passed_tests"] for check in workspace if check["name"] == "test")
    assert tests == 64
    repeated = read(EVIDENCE / "bench-concrete-cpu-samples.json")
    assert repeated["minimum_speedup"] < repeated["median_speedup"] < 1.0
    benches["concrete-cpu"]["speedup"] = repeated["median_speedup"]
    benches["concrete-cpu"]["samples"] = repeated["samples"]
    return {"gates": gates, "diffs": diffs, "benchmarks": benches,
            "legacy_shadows": {"replays": legacy["mode_replays"],
                               "shadow_comparisons": legacy["shadow_comparisons"], "mismatches": 0},
            "concrete_cpu_shadows": {"replays": sum(c["cases"] for c in typed["checks"]),
                                     "shadow_comparisons": next(c["cases"] for c in typed["checks"] if c["mode"] == "shadow"),
                                     "mismatches": 0},
            "native_arm32_probes": {"cases": probes["arm32_cases"], "runs_per_case": probes["runs_per_case"]},
            "workspace": workspace, "workspace_test_count": tests}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run-gates", action="store_true", help="rerun gates, diffs and benchmarks")
    parser.add_argument("--run-workspace", action="store_true", help="rerun fmt, clippy, tests and release checks")
    parser.add_argument("--run-shadows", action="store_true", help="replay all CPU corpora in every shadow mode")
    args = parser.parse_args()
    EVIDENCE.mkdir(exist_ok=True)
    if args.run_gates:
        run_gates()
    if args.run_workspace:
        run_workspace()
    if args.run_shadows:
        run_shadows()
    baseline = audit_baseline()
    native = audit_native()
    dependencies = audit_production_dependencies()
    reports = audit_reports()
    checkpoint_baseline = audit_checkpoint_baseline()
    lockfile = audit_lockfile()
    port_map = audit_map()
    validation = {"passed": True, "checkpoint": "ADR-012", "baseline_audit": baseline,
                  "checkpoint_source_manifest": checkpoint_baseline,
                  "lockfile_audit": lockfile, "port_map": port_map,
                  "native_provenance": native, "production_dependencies": dependencies,
                  "validation": reports,
                  "limitations": [
                      "The JSON scenario bridge is a verification transport, not the plain Rust consumer API.",
                      "The scenario bridge benchmark is slower than the native oracle; no speed improvement is claimed.",
                      "Decoder equivalence is finite-corpus evidence; Capstone version differs from the native oracle.",
                  ]}
    save(EVIDENCE / "validation.json", validation)
    print(json.dumps({"passed": True, "recorded_cases": native["recorded_cases"],
                      "workspace_tests": reports["workspace_test_count"],
                      "gates": reports["gates"], "diffs": reports["diffs"],
                      "concrete_cpu_speedup": reports["benchmarks"]["concrete-cpu"]["speedup"]}, indent=2))


if __name__ == "__main__":
    main()
