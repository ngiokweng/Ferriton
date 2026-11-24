"""Freeze native planning evidence while preserving every existing implementation checkpoint."""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import re
import shutil
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
RELEASE = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
RUNS = 10


def load(name, path):
    """Load an unchanged helper under a distinct module name."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


model = load("expression_model", HERE / "corpus.py")
facade = load("expression_facade", HERE / "adapter/instruction_expression.py")


def digest(path):
    """Hash exact bytes, retaining historical line endings."""
    return sha256(path.read_bytes()).hexdigest()


def read(path):
    """Decode JSON with support for historical Windows BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def compact(value):
    """Serialize a stable request without changing array order."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def freeze(name, value, lines=False):
    """Create evidence once and reject later changes to its exact contents."""
    text = "".join(compact(row) + "\n" for row in value) if lines else json.dumps(value, indent=2) + "\n"
    path = HERE / name
    if path.exists():
        assert path.read_bytes() == text.encode("utf-8"), f"Frozen evidence changed: {path}"
    else:
        path.write_text(text, encoding="utf-8", newline="\n")


def run(*args, log=None):
    """Run a checked subprocess and retain full diagnostics within this checkpoint."""
    result = subprocess.run(list(map(str, args)), cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace", timeout=1800)
    if log:
        path = HERE / "logs" / f"{log}.log"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(result.stdout + result.stderr, encoding="utf-8", newline="\n")
    if result.returncode:
        raise RuntimeError(f"{args}: {result.returncode}\n{(result.stdout + result.stderr)[-6500:]}")
    return result.stdout


def preserve():
    """Verify old files, archived documentation, source locks and unchanged native binaries."""
    assert sys.version_info[:2] == (3, 14), "Use the retained isolated Python 3.14 runtime."
    baseline = read(HERE / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = HERE / "before" / name if name in baseline["docs"] else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    inventory = read(ROOT / "rust/instruction-read-planning/source-inventory.json")
    lock = read(ROOT / "rust/source-lock.json")
    for name, wanted in (lock | inventory["sources"]).items():
        assert digest(SOURCE / name) == wanted, name
    for path in (RELEASE / "triton.dll", ROOT / "rust/oracle-native/triton.pyd"):
        assert digest(path) == inventory["native_dll_sha256"]
    if (HERE / "source-inventory.json").exists():
        current = read(HERE / "source-inventory.json")
        for name, wanted in current["sources"].items():
            assert digest(SOURCE / name) == wanted, name
        for name, wanted in current["fixture_sources"].items():
            assert digest(HERE / name) == wanted, name
        assert digest(HERE / "native-build/Release/instruction_expression_oracle.dll") == current["observer_dll_sha256"]
        for binary, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
            assert digest(HERE / "native-build/Release" / binary) == current[key]
    if (HERE / "supplemental-results.json").exists():
        extra = read(HERE / "supplemental-results.json")
        for name, wanted in extra["fixture_sources"].items():
            assert digest(HERE / name) == wanted, name
        assert digest(HERE / "native-build/supplement/Release/instruction_expression_supplement.dll") == extra["observer_dll_sha256"]
        for binary, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
            assert digest(HERE / "native-build/supplement/Release" / binary) == current[key]
    return {"prior_files_preserved": len(baseline["files"]) - len(baseline["docs"]),
            "documentation_before_images": len(baseline["docs"]), "source_lock_entries": len(lock)}


def native():
    """Repeat native witnesses, independently check invariants and freeze exact observations."""
    inputs, observations = [], []
    families, errors = Counter(), Counter()
    assertions = printers = semantic_rows = 0
    for request in model.workloads():
        text = compact(request)
        first = None
        for _ in range(RUNS):
            actual = facade.scenario(text)
            checked = model.validate(request, json.loads(actual))
            if first is None:
                first = actual
            assert actual == first, ("Nondeterministic observation", request)
        rows = json.loads(first)
        assertions += checked
        printers += sum(row[0] == "print" for row in rows)
        semantic_rows += sum(row[0] != "print" for row in rows)
        families[request["family"]] += 1
        errors.update(row[1] for row in rows if row[0] == "error")
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": first})
    canonical = compact(dict(arch="arm32", family="register", a=0, b=0, c=0))
    valid = [canonical.replace('"a":0', '"a":-0'), canonical.replace('"arch"', '"\\u0061rch"'),
             '{"a":999,' + canonical[1:], " \t" + json.dumps(json.loads(canonical), indent=2) + "\n"]
    for text in valid:
        wanted = facade.scenario(canonical)
        assert all(facade.scenario(text) == wanted for _ in range(RUNS))
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": wanted})
    invalid = list(model.invalid_requests())
    for text in invalid:
        assert all(facade.scenario(text) == facade.INVALID for _ in range(RUNS)), text
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": facade.INVALID})
    assert len(inputs) == len({row["args"][0] for row in inputs})
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    inventory = read(ROOT / "rust/instruction-read-planning/source-inventory.json")
    inventory.pop("fixture_sources", None)
    inventory["observer_dll_sha256"] = digest(HERE / "native-build/Release/instruction_expression_oracle.dll")
    inventory["fixture_sources"] = {name: digest(HERE / name) for name in
                                    ("native/observe.cpp", "native/CMakeLists.txt", "adapter/instruction_expression.py", "corpus.py")}
    inventory["sources"].update({name: digest(SOURCE / name) for name in
                                  ("src/libtriton/engines/symbolic/symbolicExpression.cpp", "src/libtriton/engines/symbolic/symbolicSimplification.cpp")})
    freeze("source-inventory.json", inventory)
    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json", log="analyze"))
    assert analysis["start_here"] == ["instruction_expression.py"]
    assert not analysis["dependencies"] and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    freeze("analysis.json", analysis)
    result = {"native_scenarios": sum(families.values()), "families": dict(families),
              "identical_runs_per_request": RUNS, "independent_invariant_assertions_per_pass": assertions,
              "semantic_observation_rows_per_pass": semantic_rows, "exact_printer_rows_per_pass": printers,
              "valid_transport_cases": len(valid), "invalid_requests": len(invalid), "recordable_cases": len(inputs),
              "reachable_error_messages": dict(sorted(errors.items())),
              "model_boundary": "Arithmetic, effects, identity, selected metadata, callback phases and ID attachment are independently checked. Full printer strings and all other observation fields are frozen native regression evidence."}
    freeze("native-results.json", result)
    print(json.dumps(result, indent=2), flush=True)


def legacy():
    """Reuse unchanged retained replay code with this checkpoint's preservation boundary."""
    module = load("expression_retained", ROOT / "rust/context-lea-planning/verify.py")
    module.preserve = preserve
    module.HERE = HERE
    module.freeze = freeze
    return module


def supplemental():
    """Freeze separate custom-operand/identity evidence and verify combined-facade preservation."""
    extra_model = load("expression_extra_model", HERE / "supplemental.py")
    combined = load("expression_combined", HERE / "candidate/instruction_expression.py")
    inputs, observations = [], []
    families = Counter()
    assertions = printers = semantic_rows = 0
    for request in extra_model.workloads():
        text = compact(request)
        first = None
        for _ in range(RUNS):
            actual = combined.scenario(text)
            checked = extra_model.validate(request, json.loads(actual))
            if first is None:
                first = actual
            assert actual == first, ("Nondeterministic supplemental observation", request)
        rows = json.loads(first)
        assertions += checked
        printers += sum(row[0] == "print" for row in rows)
        semantic_rows += sum(row[0] != "print" for row in rows)
        families[request["family"]] += 1
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": first})
    invalid = list(extra_model.invalid_requests())
    for text in invalid:
        assert all(combined.scenario(text) == facade.INVALID for _ in range(RUNS)), text
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": facade.INVALID})
    initial = [json.loads(line) for line in (HERE / "observations.jsonl").read_text(encoding="utf-8").split("\n") if line]
    assert all(combined.scenario(*case["args"]) == case["ok"] for case in initial)
    freeze("supplemental-inputs.jsonl", inputs, lines=True)
    freeze("supplemental-observations.jsonl", observations, lines=True)
    freeze("combined-inputs.jsonl", [{"fn": row["fn"], "args": row["args"]} for row in initial] + inputs, lines=True)
    freeze("combined-observations.jsonl", initial + observations, lines=True)
    analysis = json.loads(run("rust-anything", "analyze", HERE / "candidate", "--lang", "python", "--json", log="analyze-combined"))
    assert analysis["start_here"] == ["instruction_expression.py"] and not analysis["dependencies"]
    freeze("analysis-combined.json", analysis)
    result = {"native_scenarios": sum(families.values()), "families": dict(families),
              "identical_runs_per_request": RUNS, "independent_invariant_assertions_per_pass": assertions,
              "semantic_observation_rows_per_pass": semantic_rows, "exact_printer_rows_per_pass": printers,
              "invalid_requests": len(invalid), "recordable_cases": len(inputs),
              "initial_cases_preserved_by_combined_facade": len(initial),
              "observer_dll_sha256": digest(HERE / "native-build/supplement/Release/instruction_expression_supplement.dll"),
              "fixture_sources": {name: digest(HERE / name) for name in
                                   ("native-supplement/observe.cpp", "native-supplement/CMakeLists.txt", "candidate/instruction_expression.py", "supplemental.py")}}
    freeze("supplemental-results.json", result)
    print(json.dumps(result, indent=2), flush=True)


def replay(name):
    """Replay one prior adapter in native and freshly built Rust code."""
    helper = legacy()
    result = helper.native_replay(name)
    count = helper.rust_replay(ROOT / "rust" / (name.replace("_", "-") + "-unit"))
    assert result["native"] == count
    return result | {"rust": count}


def retained():
    """Build before loading Windows DLLs, then replay every retained adapter unchanged."""
    run("cargo", "build", "--workspace", "--locked", "--offline", log="workspace-debug")
    units = sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json"))
    assert len(units) == 32

    def one(unit):
        name = unit.name.removesuffix("-unit").replace("-", "_")
        result = json.loads(run(sys.executable, __file__, "--replay", name, log="retained-" + name))
        print(f"Retained {name}: native/Rust {result['rust']}/{result['rust']}", flush=True)
        return name, result

    with ThreadPoolExecutor(max_workers=3) as pool:
        results = dict(pool.map(one, units))
    count = sum(row["rust"] for row in results.values())
    assert count == 40479
    helper = legacy()

    def bootstrap_freeze(name, value):
        # The first projection predates imported historical receipts. Receipt-bearing
        # maps are frozen separately; reproduce every other bootstrap field exactly.
        if name == "port-map.json" and (HERE / name).exists():
            value = json.loads(json.dumps(value))
            for port in value["ports"]:
                port.pop("last_diff", None)
        freeze(name, value)

    helper.freeze = bootstrap_freeze
    mapped = helper.port_map(units)
    assert mapped == 32
    mirror = HERE / "native-build/relocated-reference"
    crates = HERE / "native-build/relocated-crates"
    run("rust-anything", "map", mirror, "--crates", crates, "--check", "--write", log="map-write")
    shutil.copyfile(mirror / "rust/PORT_MAP.md", HERE / "PORT_MAP.md")
    freeze("retained-results.json", {"adapters": len(results), "native_cases": count,
                                     "rust_cases": count, "mapped_ports": mapped, "replays": results})


def workspace():
    """Check the unchanged locked workspace and its binding-free Context dependency tree."""
    commands = {
        "fmt": ["fmt", "--all", "--", "--check"],
        "check": ["check", "--workspace", "--all-targets", "--locked", "--offline"],
        "clippy": ["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"],
        "test": ["test", "--workspace", "--locked", "--offline"],
        "release": ["build", "--workspace", "--release", "--locked", "--offline"],
    }
    results = {}
    for name, args in commands.items():
        output = run("cargo", *args, log="workspace-" + name)
        results[name] = {"passed": True}
        if name == "test":
            results[name]["tests_passed"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", output)))
        print(f"Workspace {name} passed", flush=True)
    tree = run("cargo", "tree", "-p", "ferriton-arm-context-core", "--edges", "normal", "--locked", "--offline", log="core-tree")
    assert not any(name in tree.lower() for name in ("pyo3", "oracle", "instruction-expression"))
    freeze("workspace-results.json", results)


def measured_map():
    """Carry verified prior diff receipts into isolated copies and regenerate the measured map."""
    crates = HERE / "native-build/relocated-crates"
    sources = HERE / "native-build/relocated-reference"
    provenance = {}
    for unit in sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json")):
        prior = ROOT / "rust/instruction-read-integration/relocated-crates/rust" / unit.name
        history = prior / ".rust-anything/diff-history.jsonl"
        assert history.exists(), history
        assert digest(unit / "src/port.rs") == digest(prior / "src/port.rs"), unit.name
        target = crates / unit.name
        (target / ".rust-anything").mkdir(parents=True, exist_ok=True)
        (target / "src").mkdir(parents=True, exist_ok=True)
        shutil.copyfile(history, target / ".rust-anything/diff-history.jsonl")
        shutil.copyfile(unit / "src/port.rs", target / "src/port.rs")
        provenance[unit.name] = {"prior_receipt": history.relative_to(ROOT).as_posix(),
                                 "receipt_sha256": digest(history), "unchanged_port_sha256": digest(unit / "src/port.rs")}
    mapped = json.loads(run("rust-anything", "map", sources, "--crates", crates, "--check", "--json", log="measured-map"))
    assert len(mapped["ports"]) == 32 and not mapped["not_ported"]
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    assert all(port.get("last_diff") == [port["cases"], port["cases"]] for port in mapped["ports"])
    freeze("map-history-provenance.json", provenance)
    freeze("measured-port-map.json", mapped)
    run("rust-anything", "map", sources, "--crates", crates, "--check", "--write", log="measured-map-write")
    shutil.copyfile(sources / "rust/PORT_MAP.md", HERE / "PORT_MAP.md")
    print("Measured map: 32 unchanged ports, 40479 cases; prior diff receipts verified", flush=True)


def report():
    """Assemble current evidence without claiming an unimplemented bridge, diff or gate."""
    initial = read(HERE / "native-results.json")
    extra = read(HERE / "supplemental-results.json")
    result = {"passed": True, "checkpoint": "ADR-060 instruction-associated register/volatile expression native planning",
              "native": initial, "supplemental": extra, "retained": read(HERE / "retained-results.json"),
              "workspace": read(HERE / "workspace-results.json"), "preservation": preserve(),
              "production_rust_changed": False, "new_bridge_generated": False, "new_gate_diff_or_benchmark_claimed": False,
              "plan": "rust/instruction-expression-plan.md", "research": "rust/research/instruction-write-contracts.md"}
    mapped = read(HERE / "measured-port-map.json")
    assert len(mapped["ports"]) == 32 and all(port.get("last_diff") == [port["cases"], port["cases"]] for port in mapped["ports"])
    result["measured_map"] = {"adapters": 32, "cases": sum(port["cases"] for port in mapped["ports"]),
                              "prior_diff_receipts_verified": 32, "fresh_native_and_rust_replay": True}
    for key in ("native_scenarios", "recordable_cases", "independent_invariant_assertions_per_pass", "semantic_observation_rows_per_pass", "exact_printer_rows_per_pass"):
        result["total_" + key] = initial[key] + extra[key]
    result["checkpoint_sources_sha256"] = {name: digest(HERE / name) for name in
                                           ("verify.py", "build.py", "build_supplement.py", "native/observe.cpp", "native/CMakeLists.txt", "adapter/instruction_expression.py", "corpus.py",
                                            "native-supplement/observe.cpp", "native-supplement/CMakeLists.txt", "candidate/instruction_expression.py", "supplemental.py")}
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in
                                      ("rust/instruction-expression-plan.md", "rust/research/instruction-write-contracts.md", "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md")}
    freeze("validation.json", result)
    print(json.dumps({"passed": True, "native_cases": result["total_recordable_cases"],
                      "retained_cases": result["retained"]["rust_cases"], "preservation": result["preservation"]}), flush=True)


def main():
    """Run verification in separate processes so loaded Windows DLLs never block builds."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("native", "supplemental", "workspace", "retained", "map", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    preserve()
    if args.replay:
        print(json.dumps(replay(args.replay)))
    elif args.part:
        {"native": native, "supplemental": supplemental, "workspace": workspace, "retained": retained, "map": measured_map, "report": report}[args.part]()
    else:
        for part in ("native", "supplemental", "workspace", "retained", "map", "report"):
            print(run(sys.executable, __file__, part, log="part-" + part), flush=True)


if __name__ == "__main__":
    main()
