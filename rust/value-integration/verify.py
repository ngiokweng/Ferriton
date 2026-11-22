"""Verify the binding-free values/CPU metadata checkpoint without replacing recordings."""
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
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
UNITS = {"aarch64": 201, "arm32": 802, "arm-operands": 1815, "architecture-values": 2049}
CORE = "ferriton-architecture-values-core"


def read(path):
    return json.loads(path.read_text(encoding="utf-8-sig"))


def save(name, value):
    (HERE / name).write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def run(command, **kwargs):
    result = subprocess.run(list(map(str, command)), cwd=REPO, capture_output=True,
                            text=True, encoding="utf-8", errors="replace", **kwargs)
    assert result.returncode == 0, (command, result.stdout, result.stderr)
    return result


def gates():
    tool = REPO.parent / "rust-anything/target/debug/rust-anything.exe"
    for unit in UNITS:
        for step in ("gate", "diff", "bench"):
            result = run([tool, step, f"rust/{unit}-unit", "--json"])
            value = json.loads(result.stdout)
            save(f"{step}-{unit}.json", value)
            (HERE / f"{step}-{unit}.log").write_text(result.stderr, encoding="utf-8")
            print(f"{unit}: {step} passed", flush=True)


def workspace():
    checks = []
    for name, arguments in (
        ("fmt", ["fmt", "--all", "--", "--check"]),
        ("clippy", ["clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"]),
        ("test", ["test", "--workspace", "--locked"]),
        ("release-build", ["build", "--workspace", "--release", "--locked"]),
        ("consumer-build", ["build", "-p", "ferriton-aarch64-core", "--example", "shared_metadata", "--release", "--locked"]),
    ):
        result = run(["cargo", *arguments])
        output = result.stdout + result.stderr
        log = f"workspace-{name}.log"
        (HERE / log).write_text(output, encoding="utf-8")
        row = {"name": name, "passed": True, "log": log}
        if name == "test":
            row["passed_tests"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed;", output)))
        checks.append(row)
        print(f"workspace {name}: passed", flush=True)
    executable = REPO / "target/release/examples/shared_metadata.exe"
    env = os.environ.copy()
    for key in ("PYTHONPATH", "PYTHONHOME"):
        env.pop(key, None)
    with tempfile.TemporaryDirectory(prefix="ferriton-values-") as directory:
        result = subprocess.run([str(executable)], cwd=directory, env=env,
                                capture_output=True, text=True, check=True)
    expected = "AArch64: 997 registers, x0:64 bv[63..0]; ARM32: 21 registers, r0:32 bv[31..0]; bv[511..0]; 0x100:16 bv[15..0]"
    assert result.stdout.strip() == expected, result.stdout
    checks.append({"name": "consumer-run", "passed": True, "stdout": expected,
                   "working_directory": "empty temporary directory", "executable_sha256": digest(executable)})
    save("workspace-checks.json", checks)
    print(expected, flush=True)


def shadows():
    # Reuse workers; keep prior checkpoint reports intact.
    # Native checks here duplicate no implementation and compare retained recordings.
    probe = REPO / "rust/oracle-native/cpu-probe-build/Release/cpu_probe.exe"
    native = read(REPO / "rust/arm32-unit/native-cases.json")
    for case in native:
        command = [probe, "--arm32-decode", "thumb" if case["thumb"] else "arm", case["address"], case["code"]]
        for _ in range(2):
            assert json.loads(run(command).stdout) == case["expected"]
    run([probe])
    save("native-probes.json", {"passed": True, "cases": len(native), "runs_per_case": 2, "sha256": digest(probe)})
    checks = []
    for unit in UNITS:
        for mode in ("old", "shadow", "new", "kill-switch"):
            env = os.environ.copy()
            env["PYTHONUTF8"] = "1"
            for key in list(env):
                if key.startswith("RUST_ANYTHING_UNIT_"):
                    env.pop(key)
            env["RUST_ANYTHING_MODE"] = "new" if mode == "kill-switch" else mode
            if mode == "kill-switch":
                env["RUST_ANYTHING_UNIT_FERRITON_" + unit.upper().replace("-", "_")] = "original"
            command = [sys.executable, "rust/architecture-values-unit/check_shadow.py", "--mode", mode] if unit == "architecture-values" else [
                sys.executable, "rust/decoder-properties/check_shadows.py", "--unit", unit, "--mode", mode]
            row = json.loads(run(command, env=env, timeout=120).stdout)
            row["unit"] = unit
            checks.append(row)
        print(f"{unit}: four full-corpus shadow modes passed", flush=True)
    save("shadow-result.json", {"passed": True, "checks": checks})


def dependency_audit():
    # Resolve the production targets alone: workspace feature union would enable
    # the independent verification packages, obscuring the production closure.
    report = {}
    for name, folder in ((CORE, "architecture-values-core"), ("ferriton-aarch64-core", "aarch64-core"), ("ferriton-arm32-core", "arm32-core")):
        metadata = json.loads(run(["cargo", "metadata", "--locked", "--format-version", "1",
                                   "--manifest-path", f"rust/{folder}/Cargo.toml"]).stdout)
        packages = {p["id"]: p for p in metadata["packages"]}
        nodes = {n["id"]: n for n in metadata["resolve"]["nodes"]}
        package = next(p for p in packages.values() if p["name"] == name)
        seen, pending = set(), [package["id"]]
        while pending:
            key = pending.pop()
            if key in seen:
                continue
            seen.add(key)
            pending.extend(d["pkg"] for d in nodes[key]["deps"])
        names = sorted(packages[k]["name"] for k in seen)
        assert not any("pyo3" in n or n in ("triton", "ferriton-architecture-values", "ferriton-aarch64", "ferriton-arm32", "ferriton-arm-operands") for n in names), names
        if name == CORE:
            assert not any("aarch64" in n or "arm32" in n or "capstone" in n for n in names)
        target = next(t for t in package["targets"] if "lib" in t["kind"])
        assert target["crate_types"] == ["lib"]
        report[name] = {"source": Path(target["src_path"]).resolve().relative_to(REPO).as_posix(),
                        "dependency_closure_including_dev": names, "python_dependency": False}
    save("dependency-audit.json", report)
    return report


def audit():
    assert run(["git", "-C", ORIGINAL, "rev-parse", "HEAD"]).stdout.strip() == PIN
    assert not run(["git", "-C", ORIGINAL, "status", "--porcelain"]).stdout.strip()
    sources = read(REPO / "rust/source-lock.json")
    for name, expected in sources.items():
        assert digest(ORIGINAL / name) == expected, name
    baseline = read(HERE / "baseline.json")["sha256"]
    intended = {p.relative_to(HERE / "before").as_posix() for p in (HERE / "before").rglob("*") if p.is_file()}
    for name in intended:
        assert digest(HERE / "before" / name) == baseline[name], name
    retained = {n: h for n, h in baseline.items() if n not in intended}
    for name, expected in retained.items():
        assert digest(REPO / name) == expected, name
    # Confirm the prior production methods and characterization logic are intact.
    def lines(text):
        return [line.strip() for line in text.splitlines() if line.strip()]
    before = (HERE / "before/rust/architecture-values-unit/src/port.rs").read_text(encoding="utf-8")
    after = (REPO / "rust/architecture-values-unit/src/port.rs").read_text(encoding="utf-8")
    old_values, old_verification = before.split("#[derive(Clone, Copy)]\nenum Kind", 1)
    old_values = old_values.replace('use pyo3::{\n    prelude::*,\n    types::{PyBool, PyInt, PyList},\n};\n', '').replace('use serde_json::{Value, json};\n', '')
    assert lines(old_values) == lines(after.split('#[cfg(feature = "verification")]', 1)[0])
    new_verification = after.split("#[derive(Clone, Copy)]\n    enum Kind", 1)[1]
    def formatted_module(body):
        result = subprocess.run(["rustfmt", "--edition", "2024"], input=body,
                                capture_output=True, text=True, encoding="utf-8", check=True)
        return result.stdout
    prefix = "mod verification {\n#[derive(Clone, Copy)]\nenum Kind"
    # Adding a module changes indentation, so rustfmt may add braces/wrap arms.
    old_module = prefix + old_verification.split("#[cfg(test)]", 1)[0] + "}\n"
    new_module = prefix + new_verification.split("#[cfg(test)]", 1)[0]
    assert formatted_module(old_module) == formatted_module(new_module)
    for unit, cpu in (("aarch64", "Aarch64Cpu"), ("arm32", "Arm32Cpu")):
        name = f"rust/{unit}-unit/src/port.rs"
        old = (HERE / "before" / name).read_text(encoding="utf-8")
        new = (REPO / name).read_text(encoding="utf-8")
        new = re.sub(r"impl ferriton_architecture_values_core::RegisterSource for " + cpu + r" \{.*?\n\}\n\n", "", new, flags=re.S)
        assert old == new, name
    old_lock = tomllib.loads((HERE / "before/Cargo.lock").read_text())
    new_lock = tomllib.loads((REPO / "Cargo.lock").read_text())
    added = [p for p in new_lock["package"] if p["name"] == CORE]
    assert len(added) == 1 and "source" not in added[0]
    new_lock["package"] = [p for p in new_lock["package"] if p["name"] != CORE]
    for package in new_lock["package"]:
        if CORE in package.get("dependencies", []):
            package["dependencies"].remove(CORE)
    assert old_lock == new_lock
    results = {}
    for unit, count in UNITS.items():
        gate, diff = read(HERE / f"gate-{unit}.json"), read(HERE / f"diff-{unit}.json")
        assert gate["passed"] and len(gate["checks"]) == 12 and all(c["passed"] for c in gate["checks"])
        assert diff["passed"] == diff["total"] == count and diff["failed"] == 0
        results[unit] = {"gate_checks": 12, "diff": count, "benchmark": read(HERE / f"bench-{unit}.json")}
    checks = read(HERE / "workspace-checks.json")
    assert all(c["passed"] for c in checks)
    tests = next(c["passed_tests"] for c in checks if c["name"] == "test")
    assert tests == 57, tests
    shadow = read(HERE / "shadow-result.json")
    assert shadow["passed"] and len(shadow["checks"]) == 16
    for c in shadow["checks"]:
        assert c["cases"] == UNITS[c["unit"]] and c["mismatches"] == 0
    dependencies = dependency_audit()
    report = {"checkpoint": "binding-free values and typed CPU metadata", "decision": "ADR-011",
              "oracle_commit": PIN, "original_worktree_clean": True, "source_fingerprints_matched": len(sources),
              "retained_artifact_sha256": retained, "retained_corpora": sum(n.endswith("/cases.jsonl") for n in retained),
              "existing_value_methods_and_verification_logic_unchanged": True, "cpu_changes_only_add_register_source": True,
              "prior_lockfile_packages_unchanged_except_local_core_links": True, "new_registry_dependencies": [],
              "results": results, "workspace_tests": tests, "workspace_checks": checks, "dependencies": dependencies,
              "shadow": shadow, "native_probes": read(HERE / "native-probes.json"),
              "generated_bindings_modified": False, "known_differences": [], "float_tolerance_changes": False}
    save("validation.json", report)
    print(json.dumps({"gates": len(results), "diff_cases": sum(UNITS.values()), "workspace_tests": tests,
                      "retained_artifacts": len(retained), "retained_corpora": report["retained_corpora"],
                      "source_fingerprints": len(sources)}, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--run-gates", action="store_true")
    parser.add_argument("--run-workspace", action="store_true")
    parser.add_argument("--run-shadows", action="store_true")
    options = parser.parse_args()
    if options.run_gates:
        gates()
    if options.run_workspace:
        workspace()
    if options.run_shadows:
        shadows()
    audit()
