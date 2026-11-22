"""Audit the approved implementation without rewriting historical native evidence."""
from hashlib import sha256
from collections import Counter
import difflib
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys
import tomllib
import zipfile

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
PLANNING = REPO / "rust/symbolic-array-memory-planning"
UNIT = REPO / "rust/symbolic-array-memory-unit"
sys.path.insert(0, str(PLANNING))
spec = importlib.util.spec_from_file_location("native_planning_verifier", PLANNING / "verify.py")
native = importlib.util.module_from_spec(spec)
spec.loader.exec_module(native)
from checks import DIRECT, OLD

ALLOWED = {
    "Cargo.toml", "Cargo.lock", "rust/aarch64-unit/src/port.rs",
    "rust/arm32-unit/src/port.rs", "rust/architecture-values-unit/src/port.rs",
    "rust/ast-foundation-unit/src/port.rs", "rust/symbolic-memory-unit/src/port.rs",
    "rust/ast-foundation-core/tests/symbolic_memory.rs",
    "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/PORT_MAP.md", "rust/GLOSSARY.md",
}

def digest(path):
    return sha256(path.read_bytes()).hexdigest()

def read(path):
    return json.loads(path.read_text(encoding="utf-8"))

def save(name, value):
    (HERE / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")

def lines(path):
    return [json.loads(row) for row in path.read_text(encoding="utf-8").split("\n") if row]

def run(*args):
    result = subprocess.run(args, cwd=REPO, capture_output=True, encoding="utf-8", timeout=600)
    assert result.returncode == 0, (args, result.stdout, result.stderr)
    return result.stdout

def oracle_state():
    original = native.ORIGINAL
    assert run("git", "-C", str(original), "rev-parse", "HEAD").strip() == native.PIN
    assert not run("git", "-C", str(original), "status", "--porcelain=v1", "-uno")
    lock = read(REPO / "rust/source-lock.json")
    inventory = read(PLANNING / "source-inventory.json")["sha256"]
    assert all(digest(original / path) == value for path, value in {**lock, **inventory}.items())
    return {"commit": native.PIN, "tracked_worktree_clean": True, "source_lock_count": len(lock),
            "selected_source_count": len(inventory), "full_status": run("git", "-C", str(original), "status", "--porcelain=v1")}

def native_audit():
    from symbolic_array_memory import scenario, triton
    state = oracle_state()
    expected = read(PLANNING / "validation.json")
    state["pyd_sha256"] = digest(Path(triton.__file__))
    assert state["pyd_sha256"] == expected["oracle"]["pyd_sha256"]
    observations = lines(PLANNING / "observations.jsonl")
    workloads = list(native.workloads())
    assert len(observations) == len(workloads) == 158
    assertions = 0
    operations = 0
    sys.path.insert(0, str(UNIT / "python"))
    from ferriton_symbolic_array_memory import scenario as port
    for case, saved in zip(workloads, observations, strict=True):
        assert all(case[key] == saved[key] for key in case)
        request = native.compact({"arch": case["arch"], "ops": case["ops"]})
        for _ in range(10):
            assert json.loads(scenario(request)) == saved["actual"], (case["arch"], case["name"])
        actual = json.loads(port(request))
        assert actual == saved["actual"], (case["arch"], case["name"])
        assertions += native.assert_contract(case, actual)
        operations += len(case["ops"])
    for case in lines(UNIT / "cases.jsonl"):
        assert port(*case["args"]) == case["ok"]
        assert scenario(*case["args"]) == case["ok"]
    tests = native.original_methods(triton)
    retained = {}
    for unit in OLD:
        retained[unit] = int(run(sys.executable, str(PLANNING / "verify.py"), "--replay", unit))
    assert sum(retained.values()) == 30_221
    assert oracle_state() == {key: value for key, value in state.items() if key != "pyd_sha256"}
    evidence = {str(path.relative_to(REPO)).replace("\\", "/"): digest(path) for path in (
        PLANNING / "verify.py", PLANNING / "corpus.py", PLANNING / "observations.jsonl",
        PLANNING / "validation.json", UNIT / "cases.jsonl", UNIT / "recorded-from.json",
    )}
    report = {"passed": True, "oracle": state, "scenarios": len(workloads), "native_runs_per_scenario": 10,
              "operations_per_run": operations, "independent_assertions": assertions,
              "new_recorded_cases": len(lines(UNIT / "cases.jsonl")), "original_tests": tests,
              "retained_native_replays": retained, "retained_native_replay_total": sum(retained.values()),
              "evidence_sha256": evidence}
    save("native-evidence.json", report)
    print(json.dumps({key: report[key] for key in ("passed", "scenarios", "operations_per_run", "independent_assertions", "retained_native_replay_total")}))

def final_audit():
    baseline = read(HERE / "baseline.json")
    changed = {path for path, expected in baseline.items() if digest(REPO / path) != expected}
    assert changed <= ALLOWED, sorted(changed - ALLOWED)
    assert all(digest(UNIT / path) == expected for path, expected in read(HERE / "generated-bindings.json").items())
    assert all(digest(UNIT / path) == expected for path, expected in read(HERE / "initial-recording.json").items())
    tool = read(HERE / "tool.json")
    assert digest(Path(tool["executable"])) == tool["sha256"] == read(REPO / "rust/path-constraint-integration/tool.json")["sha256"]
    assert not (UNIT / "known-diffs.jsonl").exists()
    native_report = read(HERE / "native-evidence.json")
    assert native_report["passed"]
    assert oracle_state() == {key: value for key, value in native_report["oracle"].items() if key != "pyd_sha256"}
    assert all(digest(REPO / path) == expected for path, expected in native_report["evidence_sha256"].items())
    patches = []
    with zipfile.ZipFile(HERE / "before.zip") as archive:
        original_lock = tomllib.loads(archive.read("Cargo.lock").decode("utf-8"))
        current_lock = tomllib.loads((REPO / "Cargo.lock").read_text(encoding="utf-8"))
        assert [package for package in current_lock["package"] if package["name"] != "ferriton-symbolic-array-memory"] == original_lock["package"]
        original_workspace = tomllib.loads(archive.read("Cargo.toml").decode("utf-8"))
        current_workspace = tomllib.loads((REPO / "Cargo.toml").read_text(encoding="utf-8"))
        current_workspace["workspace"]["members"].remove("rust/symbolic-array-memory-unit")
        assert original_workspace == current_workspace
        for path in sorted(changed):
            before = archive.read(path).decode("utf-8").replace("\r\n", "\n").splitlines(keepends=True)
            after = (REPO / path).read_text(encoding="utf-8").splitlines(keepends=True)
            patches.extend(difflib.unified_diff(before, after, fromfile="before/" + path, tofile="after/" + path))
    (HERE / "approved-changes.patch").write_text("".join(patches), encoding="utf-8")
    commands = read(HERE / "commands.json")
    required = ["build-fixed", "diff-fixed", "graph-tests-fixed", "core-tests-passed",
                "workspace-fmt", "workspace-check", "workspace-clippy", "workspace-test", "workspace-release",
                "isolated-core-test", "isolated-observer-check", "consumer-fmt", "consumer-check", "consumer-clippy",
                "consumer-tests", "consumer-release", "consumer-small-stack", "consumer-dependencies", "core-dependencies",
                "benchmark", "generate-shadow", "shadow-replay"]
    required.append("native-verification")
    required += [f"{phase}-{unit}" for unit in OLD for phase in ("build", "diff")]
    required += ["gate-" + unit for unit in DIRECT]
    assert all(commands[name]["exit_code"] == 0 for name in required), [name for name in required if commands.get(name, {}).get("exit_code") != 0]
    retained = {}
    for unit in OLD:
        result = read(HERE / f"diff-{unit}.json")
        assert result["total"] == result["passed"] and result["failed"] == 0
        retained[unit] = result["total"]
    assert sum(retained.values()) == 30_221
    gates = {unit: read(HERE / f"gate-{unit}.json") for unit in DIRECT}
    for unit, result in gates.items():
        assert result["passed"] and len(result["checks"]) == 12 and all(check["passed"] for check in result["checks"]), (unit, result)
    mapped = json.loads(run("rust-anything", "map", str(REPO / "rust/reference"), "--crates", str(REPO / "rust"), "--check", "--json"))
    assert len(mapped["ports"]) == 21 and not mapped["not_ported"]
    assert not any(row.get("changed_upstream") for row in mapped["ports"])
    save("port-map.json", mapped)
    canonical_map = run("rust-anything", "map", str(REPO / "rust/reference"), "--crates", str(REPO / "rust"), "--check").rstrip() + "\n"
    assert (REPO / "rust/PORT_MAP.md").read_text(encoding="utf-8") == canonical_map
    for path, forbidden in (("core-dependencies.log", ("pyo3", "serde_json", "triton", "observer")),
                            ("consumer-dependencies.log", ("pyo3", "triton", "observer"))):
        # The CPU cores retain their existing JSON decoder API/dependency. The
        # standalone memory caller never uses it; the AST core has no JSON dependency.
        graph = (HERE / path).read_text(encoding="utf-8").split("warning:")[0].lower()
        assert not any(name in graph for name in forbidden), path
    tests = lambda name: sum(int(value) for value in re.findall(r"test result: ok\. (\d+) passed", (HERE / name).read_text(encoding="utf-8")))
    benchmark = read(HERE / "benchmark.json")
    errors = Counter(row["error"] for observation in lines(PLANNING / "observations.jsonl") for row in observation["actual"] if "error" in row)
    assert dict(errors) == read(PLANNING / "validation.json")["exact_errors"]
    source_windows = {
        "src/libtriton/engines/symbolic/symbolicEngine.cpp": [(123, 156), (186, 199), (383, 388), (583, 625), (859, 909), (1170, 1215), (1316, 1340)],
        "src/libtriton/context/context.cpp": [(390, 432)],
        "src/libtriton/ast/ast.cpp": [(2270, 2306)],
        "src/libtriton/ast/representations/astPcodeRepresentation.cpp": [(489, 498)],
    }
    code_lines = lambda rows: sum(bool(row.strip()) and not row.strip().startswith(("//", "/*", "*")) for row in rows)
    source_sizes = {}
    for path, windows in source_windows.items():
        source = (native.ORIGINAL / path).read_text(encoding="utf-8").splitlines()
        selected = [source[index - 1] for start, end in windows for index in range(start, end + 1)]
        source_sizes[path] = {"sha256": digest(native.ORIGINAL / path), "selected_windows_1_based_inclusive": windows, "selected_code_lines": code_lines(selected)}
    with zipfile.ZipFile(HERE / "before.zip") as archive:
        path = "rust/ast-foundation-unit/src/port.rs"
        before = archive.read(path).decode("utf-8").replace("\r\n", "\n").split("#[cfg(test)]\nmod tests")[0].splitlines()
        after = (REPO / path).read_text(encoding="utf-8").split("#[cfg(test)]\nmod tests")[0].splitlines()
        delta = list(difflib.unified_diff(before, after))
        additions = [line[1:] for line in delta if line.startswith("+") and not line.startswith("+++")]
    source_audit = {"native_contract_sources": source_sizes, "selected_native_code_lines": sum(row["selected_code_lines"] for row in source_sizes.values()),
                    "shared_model_added_or_changed_code_lines_excluding_tests": code_lines(additions),
                    "facade_size_gate": next(row for row in gates["symbolic-array-memory"]["checks"] if row["name"] == "size"),
                    "exact_native_error_messages_and_occurrences": dict(sorted(errors.items())),
                    "scope": "Selected fixed-address memory/Context and exposed CONCAT/Pcode contracts; original adapter catches native errors into observations. Allocation failure, symbolic LEA, copy/removal and instructions remain excluded."}
    save("source-audit.json", source_audit)
    assert source_audit["shared_model_added_or_changed_code_lines_excluding_tests"] <= 3 * source_audit["selected_native_code_lines"] + 50
    report = {"passed": True, "checkpoint": "ADR-038", "oracle": native_report["oracle"],
              "native": {key: native_report[key] for key in ("scenarios", "native_runs_per_scenario", "operations_per_run", "independent_assertions", "original_tests", "retained_native_replay_total")},
              "adapter_diff": read(HERE / "diff-fixed.json"), "benchmark": benchmark,
              "gate_tool": tool, "source_audit": source_audit,
              "shadow": read(HERE / "shadow-replay.json"), "direct_gates": gates,
              "retained_rust_cases": retained, "retained_rust_case_total": sum(retained.values()),
              "workspace_tests": tests("workspace-test.log"), "isolated_core_tests": tests("isolated-core-test.log"),
              "standalone_consumer_tests": tests("consumer-tests.log"),
              "deep_history": {"architectures": ["arm32", "aarch64"], "stack_bytes": 256 * 1024,
                               "stores_each": 10_000, "minimum_levels": 20_000, "retained_read_snapshots_each": 5,
                               "release_subprocess": True, "traversal_unroll_print_and_release": True},
              "preservation": {"baseline_artifacts": len(baseline), "unchanged": len(baseline) - len(changed),
                               "approved_changed_paths": sorted(changed), "new_recording_and_generated_bindings_unchanged": True,
                               "historical_planning_artifacts_unchanged": True, "known_diffs": 0},
              "dependency_audit": {"ast_core_no_python_json_oracle": True, "consumer_no_python_oracle_or_observer": True,
                                   "retained_cpu_json_decoder_dependency": True, "new_production_dependencies": 0},
              "adapter_map": {"ported": 21, "total": 21, "changed_upstream": 0},
              "implementation_sha256": {path: digest(REPO / path) for path in sorted(changed) if Path(path).suffix in (".rs", ".toml", ".lock")},
              "artifact_sha256": {str(path.relative_to(REPO)).replace("\\", "/"): digest(path) for path in (
                  HERE / "baseline.json", HERE / "before.zip", HERE / "generated-bindings.json", HERE / "initial-recording.json",
                  HERE / "setup.py", HERE / "configure.py", HERE / "run.py", HERE / "checks.py", HERE / "check_shadow.py", HERE / "verify.py",
                  HERE / "native-evidence.json", HERE / "source-audit.json", HERE / "approved-changes.patch", HERE / "README.md",
                  HERE / "consumer/Cargo.toml", HERE / "consumer/Cargo.lock", HERE / "consumer/src/main.rs",
                  UNIT / "src/port.rs", UNIT / "Cargo.toml", UNIT / "README.md",
                  UNIT / "shadow/ferriton_symbolic_array_memory_shadow.py",
                  REPO / "rust/ast-foundation-core/tests/symbolic_array_memory.rs",
                  REPO / "rust/MAP.md", REPO / "rust/DECISIONS.md", REPO / "rust/HANDOFF.md", REPO / "rust/PORT_MAP.md",
                  REPO / "rust/GLOSSARY.md",
              )},
              "required_command_results": {name: commands[name] for name in required}}
    save("validation.json", report)
    print(json.dumps({key: report[key] for key in ("passed", "checkpoint", "retained_rust_case_total", "workspace_tests", "isolated_core_tests", "standalone_consumer_tests", "preservation", "adapter_map")}, indent=2))

if __name__ == "__main__":
    if sys.argv[1:] == ["--native"]:
        native_audit()
    elif sys.argv[1:] == ["--final"]:
        final_audit()
    else:
        raise SystemExit("Use --native, then --final after all build/check phases and documentation updates")
