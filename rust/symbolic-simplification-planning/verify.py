"""Freeze direct simplification witnesses and verify the preserved Rust workspace."""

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
    """Load an unchanged helper at path under a distinct module name."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def digest(path):
    """Return SHA-256 over a file's exact bytes, including line endings."""
    return sha256(path.read_bytes()).hexdigest()


def read(path):
    """Decode a JSON artifact, accepting historical Windows BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def compact(value):
    """Serialize JSON deterministically without changing array order."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def freeze(name, value, lines=False):
    """Write evidence once and reject changes to an existing artifact."""
    content = ("".join(compact(row) + "\n" for row in value) if lines
               else json.dumps(value, indent=2) + "\n").encode("utf-8")
    path = HERE / name
    if path.exists():
        assert path.read_bytes() == content, f"Frozen evidence changed: {name}"
    else:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(content)


def run(*args, log=None):
    """Run a checked subprocess and save complete diagnostics when requested."""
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
    """Check prior files, documentation before-images, source locks and native pins."""
    assert sys.version_info[:2] == (3, 14), "Use the retained isolated Python 3.14 runtime."
    baseline = read(HERE / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = HERE / "before" / name if name in baseline["docs"] else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    prior = ROOT / "rust/instruction-expression-planning"
    inventory = read(prior / "source-inventory.json")
    lock = read(ROOT / "rust/source-lock.json")
    for name, wanted in (lock | inventory["sources"]).items():
        assert digest(SOURCE / name) == wanted, name
    assert sys.version.split()[0] == inventory["python_version"]
    for path in (RELEASE / "triton.dll", ROOT / "rust/oracle-native/triton.pyd"):
        assert digest(path) == inventory["native_dll_sha256"]
    for folder in (prior / "native-build/Release", prior / "native-build/supplement/Release"):
        assert digest(folder / "triton.dll") == inventory["native_dll_sha256"]
        assert digest(folder / "capstone.dll") == inventory["capstone_dll_sha256"]
    assert digest(prior / "native-build/Release/instruction_expression_oracle.dll") == inventory["observer_dll_sha256"]
    extra = read(prior / "supplemental-results.json")
    assert digest(prior / "native-build/supplement/Release/instruction_expression_supplement.dll") == extra["observer_dll_sha256"]
    if (HERE / "source-inventory.json").exists():
        current = read(HERE / "source-inventory.json")
        for name, wanted in current["sources"].items():
            assert digest(SOURCE / name) == wanted, name
        for name, wanted in current["fixture_sources"].items():
            assert digest(HERE / name) == wanted, name
        for name, wanted in current["binaries"].items():
            assert digest(HERE / name) == wanted, name
    return {"prior_files_preserved": len(baseline["files"]) - len(baseline["docs"]),
            "documentation_before_images": len(baseline["docs"]), "source_lock_entries": len(lock),
            "production_rust_manifests_and_lockfile_unchanged": True}


def native():
    """Repeat source-pinned native witnesses and freeze independently checked observations."""
    model = load("simplification_model", HERE / "corpus.py")
    facade = load("simplification_facade", HERE / "adapter/symbolic_simplification.py")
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
        errors.update(row[2] for row in rows if row[0] == "error")
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": first})
    canonical = compact(next(iter(model.workloads())))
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
    assert len(inputs) == len({row["args"][0] for row in inputs}), "Duplicate inputs"
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    prior = read(ROOT / "rust/instruction-expression-planning/source-inventory.json")
    inventory = {key: value for key, value in prior.items()
                 if key not in ("fixture_sources", "observer_dll_sha256")}
    for name in ("src/libtriton/engines/symbolic/symbolicSimplification.cpp",
                 "src/libtriton/callbacks/callbacks.cpp", "src/libtriton/includes/triton/callbacks.hpp",
                 "src/libtriton/ast/ast.cpp", "src/libtriton/engines/symbolic/symbolicExpression.cpp"):
        inventory["sources"][name] = digest(SOURCE / name)
    inventory["fixture_sources"] = {name: digest(HERE / name) for name in
                                    ("build.py", "native/observe.cpp", "native/CMakeLists.txt",
                                     "adapter/symbolic_simplification.py", "corpus.py")}
    inventory["binaries"] = {"native-build/Release/" + name: digest(HERE / "native-build/Release" / name)
                             for name in ("symbolic_simplification_oracle.dll", "triton.dll", "capstone.dll")}
    freeze("source-inventory.json", inventory)
    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json", log="analyze"))
    assert analysis["start_here"] == ["symbolic_simplification.py"]
    assert not analysis["dependencies"] and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    freeze("analysis.json", analysis)
    result = {"native_scenarios": sum(families.values()), "families": dict(families),
              "identical_runs_per_request": RUNS, "independent_invariant_assertions_per_pass": assertions,
              "semantic_observation_rows_per_pass": semantic_rows, "exact_printer_rows_per_pass": printers,
              "valid_transport_cases": len(valid), "invalid_requests": len(invalid), "recordable_cases": len(inputs),
              "reachable_error_messages": dict(sorted(errors.items())),
              "model_boundary": "Only assertions implemented in corpus.validate are independently derived. Full printer strings and unchecked observation fields are frozen native regression evidence; finite cases do not prove general equivalence."}
    freeze("native-results.json", result)
    print(json.dumps(result, indent=2), flush=True)


def legacy():
    """Reuse unchanged native/Rust replay helpers with this checkpoint's preservation boundary."""
    module = load("simplification_retained", ROOT / "rust/context-lea-planning/verify.py")
    module.preserve = preserve
    module.HERE = HERE
    module.freeze = freeze
    return module


def units():
    """Return the thirty-four retained characterization bridges."""
    found = sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json"))
    assert len(found) == 34
    return found


def replay(name):
    """Freshly replay one adapter against native code and its rebuilt Rust bridge."""
    helper = legacy()
    native_result = helper.native_replay(name)
    count = helper.rust_replay(ROOT / "rust" / (name.replace("_", "-") + "-unit"))
    assert native_result["native"] == count
    return native_result | {"rust": count}


def retained():
    """Build all Windows modules before replaying the full preserved corpus in subprocesses."""
    run("cargo", "build", "--workspace", "--locked", "--offline", log="workspace-debug")

    def one(unit):
        name = unit.name.removesuffix("-unit").replace("-", "_")
        result = json.loads(run(sys.executable, __file__, "--replay", name, log="retained-" + name))
        print(f"Retained {name}: native/Rust {result['rust']}/{result['rust']}", flush=True)
        return name, result

    with ThreadPoolExecutor(max_workers=3) as pool:
        results = dict(pool.map(one, units()))
    count = sum(row["rust"] for row in results.values())
    assert count == 43341
    freeze("retained-results.json", {"adapters": len(results), "native_cases": count,
                                     "rust_cases": count, "replays": results})


def measured_map():
    """Regenerate the tool's measured map using byte-matched copies and verified prior receipts."""
    helper = legacy()

    def bootstrap_freeze(name, value, lines=False):
        # The bootstrap projection precedes importing historical receipts. Keep it
        # reproducible when a later run finds those verified receipts already present.
        if name == "port-map.json":
            value = json.loads(json.dumps(value))
            for port in value["ports"]:
                port.pop("last_diff", None)
        freeze(name, value, lines=lines)

    helper.freeze = bootstrap_freeze
    assert helper.port_map(units()) == 34
    crates = HERE / "native-build/relocated-crates"
    sources = HERE / "native-build/relocated-reference"
    provenance = {}
    for unit in units():
        prior = ROOT / "rust/instruction-memory-write-integration/relocated-crates/rust" / unit.name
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
    assert len(mapped["ports"]) == 34 and not mapped["not_ported"]
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    assert all(port.get("last_diff") == [port["cases"], port["cases"]] for port in mapped["ports"])
    freeze("map-history-provenance.json", provenance)
    freeze("measured-port-map.json", mapped)
    run("rust-anything", "map", sources, "--crates", crates, "--check", "--write", log="measured-map-write")
    shutil.copyfile(sources / "rust/PORT_MAP.md", HERE / "PORT_MAP.md")
    print("Measured map: 34 unchanged ports, 43341 cases; prior diff receipts verified", flush=True)


def workspace():
    """Run required locked offline workspace checks on unchanged production code."""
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
            assert results[name]["tests_passed"] == 647
        print(f"Workspace {name} passed", flush=True)
    tree = run("cargo", "tree", "-p", "ferriton-arm-context-core", "--edges", "normal", "--locked", "--offline", log="core-tree")
    assert not any(name in tree.lower() for name in ("pyo3", "oracle", "symbolic-simplification"))
    freeze("workspace-results.json", results)


def report():
    """Seal the planning checkpoint without claiming a new Rust port, gate or benchmark."""
    native_result = read(HERE / "native-results.json")
    mapped = read(HERE / "measured-port-map.json")
    assert len(mapped["ports"]) == 34 and sum(port["cases"] for port in mapped["ports"]) == 43341
    assert all(row["passed"] for row in read(HERE / "workspace-results.json").values())
    assert read(HERE / "retained-results.json")["native_cases"] == 43341
    result = {"passed": True, "checkpoint": "ADR-064 direct solver-free simplification and explicit symbolic callback dispatch native planning",
              "native": native_result, "retained": read(HERE / "retained-results.json"),
              "workspace": read(HERE / "workspace-results.json"), "preservation": preserve(),
              "measured_map": {"adapters": 34, "cases": 43341, "prior_diff_receipts_verified": 34,
                               "fresh_native_and_rust_replay": True},
              "production_rust_changed": False, "new_bridge_generated": False,
              "new_gate_diff_or_benchmark_claimed": False,
              "plan": "rust/symbolic-simplification-plan.md",
              "research": "rust/research/symbolic-simplification-contracts.md"}
    paths = ("verify.py", "build.py", "native/observe.cpp", "native/CMakeLists.txt",
             "adapter/symbolic_simplification.py", "corpus.py")
    result["checkpoint_sources_sha256"] = {name: digest(HERE / name) for name in paths}
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in
                                      ("rust/symbolic-simplification-plan.md", "rust/research/symbolic-simplification-contracts.md",
                                       "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md")}
    artifacts = [path for path in HERE.rglob("*") if path.is_file()
                 and not {"before", "logs", "native-build", "__pycache__"}.intersection(path.relative_to(HERE).parts)
                 and path.name != "validation.json"]
    result["artifacts_sha256"] = {path.relative_to(HERE).as_posix(): digest(path)
                                for path in sorted(artifacts)}
    freeze("validation.json", result)
    print(json.dumps({"passed": True, "native_cases": native_result["recordable_cases"],
                      "retained_cases": 43341, "preservation": result["preservation"]}), flush=True)


def main():
    """Run phases separately so DLL loading cannot block later Windows builds."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("native", "workspace", "retained", "map", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    preserve()
    if args.replay:
        print(json.dumps(replay(args.replay)))
    elif args.part:
        {"native": native, "workspace": workspace, "retained": retained,
         "map": measured_map, "report": report}[args.part]()
    else:
        for part in ("native", "workspace", "retained", "map", "report"):
            print(run(sys.executable, __file__, part, log="part-" + part), flush=True)


if __name__ == "__main__":
    main()
