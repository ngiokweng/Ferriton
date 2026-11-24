"""Freeze ADR-080 native planning evidence without editing production or older proofs."""

import argparse
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
PRIOR = ROOT / "rust/memory-concretization-planning"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
ADAPTERS = 42
CASES = 67114
RUNS = 10


def load(name, path):
    """Load a retained helper under an isolated name, returning its module."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def digest(path):
    """Return the SHA-256 of exact on-disk bytes."""
    return sha256(path.read_bytes()).hexdigest()


def read(path):
    """Read JSON while accepting historical Windows BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def freeze(name, value, lines=False):
    """Write new evidence once, rejecting any later byte changes."""
    text = ("".join(json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n" for row in value)
            if lines else json.dumps(value, indent=2) + "\n")
    path = HERE / name
    if path.exists():
        assert path.read_bytes() == text.encode("utf-8"), f"Frozen evidence changed: {name}"
    else:
        path.write_text(text, encoding="utf-8", newline="\n")


def run(*args, log=None):
    """Run a checked command from ROOT and retain named diagnostics in this checkpoint."""
    result = subprocess.run(list(map(str, args)), cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace", timeout=1800)
    if log:
        path = HERE / "logs" / f"{log}.log"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(result.stdout + result.stderr, encoding="utf-8", newline="\n")
    if result.returncode:
        raise RuntimeError(f"{args}: {result.returncode}\n{(result.stdout + result.stderr)[-6000:]}")
    return result.stdout


def preserve():
    """Check the original dirty boundary, source pin and retained binary identities."""
    assert sys.version.split()[0] == "3.14.6", "Use the retained isolated Python 3.14.6 runtime."
    baseline = read(HERE / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = HERE / "before" / name if name in baseline["docs"] else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    lock = read(ROOT / "rust/source-lock.json")
    inventory = read(PRIOR / "source-inventory.json")
    for name, wanted in (lock | inventory["sources"]).items():
        assert digest(SOURCE / name) == wanted, name
    release = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(release / name) == inventory[key]
        assert digest(HERE / "native-build/Release" / name) == inventory[key]
    audit = ROOT / "rust/context-lea-integration"
    assert digest(audit / "tool-target/debug/rust-anything.exe") == read(audit / "tool-build.json")["executable_sha256"]
    return {"prior_files_preserved_in_place": len(baseline["files"]) - len(baseline["docs"]),
            "documentation_before_images": len(baseline["docs"]), "source_lock_entries": len(lock),
            "researched_native_sources": len(inventory["sources"]),
            "production_cargo_recordings_bindings_and_historical_evidence_unchanged": True}


def units():
    """Return all 42 retained verification bridges, without generating a new one."""
    found = sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json"))
    assert len(found) == ADAPTERS
    return found


# Rebind only an in-memory copy's output roots and preservation callback.
# Historical files and their original verification boundaries remain untouched.
REPLAY = load("controls_retained_mechanics", PRIOR / "verify.py")
REPLAY.HERE, REPLAY.ROOT = HERE, ROOT
REPLAY.ADAPTERS, REPLAY.CASES = ADAPTERS, CASES
REPLAY.__file__ = __file__
REPLAY.preserve, REPLAY.units = preserve, units
REPLAY.freeze, REPLAY.run = freeze, run


def native():
    """Check every native row against a separate finite model and freeze future inputs."""
    facade = load("controls_facade", HERE / "adapter/concretization_controls.py")
    model = load("controls_model", HERE / "corpus.py")
    inputs, observations = [], []
    scenarios = fields = row_count = 0
    for request in model.workloads():
        text = model.canonical(request)
        actual = facade.scenario(text)
        checked = model.validate(request, json.loads(actual))
        for _ in range(RUNS):
            assert facade.scenario(text) == actual, ("Native nondeterminism", request)
        scenarios += 1
        fields += checked
        row_count += len(json.loads(actual))
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": actual})
    request = next(model.workloads())
    base = model.canonical(request)
    variants = [json.dumps(request, indent=2), base.replace('"arch"', '"\\u0061rch"'),
                base.replace('"failure":0', '"failure":-0'),
                base.replace('"failure":0', '"failure":999,"failure":0')]
    for text in variants:
        actual = facade.scenario(base)
        assert all(facade.scenario(text) == actual for _ in range(RUNS))
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": actual})
    invalid = list(model.invalid_requests())
    for text in invalid:
        assert all(facade.scenario(text) == facade.INVALID for _ in range(RUNS)), text
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": facade.INVALID})
    assert len(inputs) == len({row["args"][0] for row in inputs})
    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json", log="analysis"))
    assert analysis["start_here"] == ["concretization_controls.py"]
    assert not analysis["dependencies"] and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    freeze("analysis.json", analysis)
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    prior = read(PRIOR / "source-inventory.json")
    inventory = {"commit": PIN, "python_version": sys.version.split()[0], "sources": prior["sources"],
                 "source_lock_sha256": digest(ROOT / "rust/source-lock.json"),
                 "native_dll_sha256": prior["native_dll_sha256"], "capstone_dll_sha256": prior["capstone_dll_sha256"],
                 "observer_dll_sha256": digest(HERE / "native-build/Release/concretization_controls_oracle.dll"),
                 "fixture_sources_sha256": {name: digest(HERE / name) for name in
                                            ("build.py", "corpus.py", "verify.py", "native/CMakeLists.txt", "native/observe.cpp",
                                             "adapter/concretization_controls.py")}}
    freeze("source-inventory.json", inventory)
    result = {"scenarios": scenarios, "runs_per_scenario": RUNS,
              "baseline_native_calls": scenarios, "deterministic_comparisons": scenarios * RUNS,
              "independently_derived_complete_rows_per_pass": row_count,
              "independently_checked_object_fields_per_pass": fields,
              "valid_transport_variants": len(variants), "invalid_transport_cases": len(invalid),
              "recordable_cases": len(inputs),
              "model_boundary": "Every row is checked by the finite source-derived model; enum IDs reuse retained ADR-010 metadata. This does not establish complete API/application equivalence or distinguish equivalent owners between observations.",
              "ordering_boundary": "Registry memberships and owner maps are sorted; callback and row order remain exact."}
    freeze("native-results.json", result)
    print(json.dumps(result, indent=2), flush=True)


def workspace():
    """Check current production and test targets with locked offline workspace commands."""
    commands = {"fmt": ["fmt", "--all", "--", "--check"],
                "check": ["check", "--workspace", "--all-targets", "--locked", "--offline"],
                "clippy": ["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"],
                "test": ["test", "--workspace", "--locked", "--offline"],
                "release": ["build", "--workspace", "--release", "--locked", "--offline"]}
    result = {}
    for name, args in commands.items():
        output = run("cargo", *args, log="workspace-" + name)
        result[name] = {"passed": True}
        if name == "test":
            result[name]["tests_passed"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", output)))
            assert result[name]["tests_passed"] == 732
        print(f"Workspace {name} passed", flush=True)
    freeze("workspace-results.json", result)


def report():
    """Seal only this checkpoint's proofs and documentation, without a new Rust gate claim."""
    native_result, retained = read(HERE / "native-results.json"), read(HERE / "retained-results.json")
    workspace_result, mapped = read(HERE / "workspace-results.json"), read(HERE / "measured-port-map.json")
    inventory = read(HERE / "source-inventory.json")
    assert retained["adapters"] == ADAPTERS
    assert retained["native_cases"] == retained["rust_cases"] == CASES
    assert all(row["passed"] for row in workspace_result.values())
    assert workspace_result["test"]["tests_passed"] == 732
    assert len(mapped["ports"]) == ADAPTERS and not mapped["not_ported"]
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    assert sum(port["cases"] for port in mapped["ports"]) == CASES
    assert native_result["recordable_cases"] == len((HERE / "inputs.jsonl").read_text(encoding="utf-8").splitlines())
    for name, wanted in inventory["fixture_sources_sha256"].items():
        assert digest(HERE / name) == wanted, name
    assert digest(HERE / "native-build/Release/concretization_controls_oracle.dll") == inventory["observer_dll_sha256"]
    result = {"passed": True, "checkpoint": "ADR-080 Context concretization controls planning",
              "native": native_result, "retained": retained, "workspace": workspace_result,
              "preservation": preserve(), "measured_map": {"adapters": ADAPTERS, "cases": CASES, "source_pins_unchanged": True},
              "production_rust_changed": False, "new_bridge_generated": False,
              "new_rust_diff_gate_benchmark_or_source_activation_claimed": False}
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in
                                      ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
                                       "rust/concretization-controls-plan.md", "rust/research/concretization-controls-contracts.md")}
    artifacts = [path for path in HERE.rglob("*") if path.is_file()
                 and not {"before", "native-build", "logs", "__pycache__"}.intersection(path.relative_to(HERE).parts)
                 and path.name != "validation.json"]
    result["artifacts_sha256"] = {path.relative_to(HERE).as_posix(): digest(path) for path in sorted(artifacts)}
    freeze("validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "preservation", "measured_map")}), flush=True)


def main():
    """Run isolated phases so DLL loading cannot obstruct later native builds."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("native", "workspace", "retained", "map", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    preserve()
    if args.replay:
        print(json.dumps(REPLAY.legacy().native_replay(args.replay)))
    elif args.part:
        {"native": native, "workspace": workspace, "retained": REPLAY.retained,
         "map": REPLAY.measured_map, "report": report}[args.part]()
    else:
        for part in ("native", "workspace", "retained", "map", "report"):
            print(run(sys.executable, __file__, part, log="part-" + part), flush=True)


if __name__ == "__main__":
    main()
