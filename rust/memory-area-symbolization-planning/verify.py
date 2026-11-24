"""Freeze ADR-074 native planning evidence without changing production or historical proofs."""

import argparse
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
PRIOR = ROOT / "rust/memory-symbolization-planning"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
RUNS = 10
ADAPTERS = 39
CASES = 51270


def load(name, path):
    """Load a helper at path under a distinct name, returning its module."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def digest(path):
    """Return the exact byte SHA-256 of path."""
    return sha256(path.read_bytes()).hexdigest()


def read(path):
    """Read a JSON object from path, accepting historical Windows BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def read_lines(path):
    """Read JSONL at LF boundaries, preserving embedded Unicode line separators."""
    return [json.loads(line) for line in path.read_text(encoding="utf-8").split("\n") if line]


def freeze(name, value, lines=False):
    """Write new evidence once, rejecting any later byte change to that name."""
    text = ("".join(json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n" for row in value)
            if lines else json.dumps(value, indent=2) + "\n")
    path = HERE / name
    if path.exists():
        assert path.read_bytes() == text.encode("utf-8"), f"Frozen evidence changed: {name}"
    else:
        path.write_text(text, encoding="utf-8", newline="\n")


def run(*args, log=None):
    """Run a checked process from ROOT, returning stdout and retaining full named logs."""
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
    """Check the initial dirty boundary, source locks, native pin and dependency DLLs."""
    assert sys.version.split()[0] == "3.14.6", "Use the retained isolated Python 3.14.6 runtime."
    baseline = read(HERE / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = HERE / "before" / name if name in baseline["docs"] else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    lock = read(ROOT / "rust/source-lock.json")
    prior = read(PRIOR / "source-inventory.json")
    for name, wanted in (lock | prior["sources"]).items():
        assert digest(SOURCE / name) == wanted, name
    release = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(release / name) == prior[key]
        assert digest(HERE / "native-build/Release" / name) == prior[key]
    return {"prior_files_preserved_in_place": len(baseline["files"]) - len(baseline["docs"]),
            "documentation_before_images": len(baseline["docs"]), "source_lock_entries": len(lock),
            "production_rust_manifests_and_prior_evidence_unchanged": True}


def native():
    """Repeat native witnesses, check independent assertions and freeze future bridge inputs."""
    facade = load("area_facade", HERE / "adapter/memory_area_symbolization.py")
    corpus = load("area_model", HERE / "corpus.py")
    inputs, observations = [], []
    scenarios = assertions = row_count = 0
    for request in corpus.workloads():
        text = corpus.canonical(request)
        actual = facade.scenario(text)
        checked = corpus.validate(request, json.loads(actual))
        for _ in range(RUNS):
            assert facade.scenario(text) == actual, ("Native nondeterminism", request)
            assert corpus.validate(request, json.loads(actual)) == checked
        scenarios += 1
        assertions += checked
        row_count += len(json.loads(actual))
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": actual})
    base = corpus.canonical(next(corpus.workloads()))
    variants = [json.dumps(next(corpus.workloads()), indent=2),
                base.replace('"arch"', '"\\u0061rch"'),
                base.replace('"optimized":0', '"optimized":-0'),
                base.replace('"optimized":0', '"optimized":999,"optimized":0')]
    for text in variants:
        expected = facade.scenario(base)
        assert all(facade.scenario(text) == expected for _ in range(RUNS))
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": expected})
    invalid = list(corpus.invalid_requests())
    for text in invalid:
        assert all(facade.scenario(text) == facade.INVALID for _ in range(RUNS)), text
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": facade.INVALID})
    assert len(inputs) == len({row["args"][0] for row in inputs})
    # Nothing is recorded until the complete matrix satisfies the independent checks.
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json", log="analysis"))
    assert analysis["start_here"] == ["memory_area_symbolization.py"]
    assert not analysis["dependencies"] and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    freeze("analysis.json", analysis)
    prior = read(PRIOR / "source-inventory.json")
    sources = read(ROOT / "rust/source-lock.json") | prior["sources"]
    for name in ("src/libtriton/includes/triton/tritonTypes.hpp", "src/libtriton/bindings/python/objects/pyTritonContext.cpp"):
        sources[name] = digest(SOURCE / name)
    inventory = {"commit": PIN, "python_version": sys.version.split()[0], "sources": sources,
                 "source_lock_sha256": digest(ROOT / "rust/source-lock.json"),
                 "native_dll_sha256": prior["native_dll_sha256"], "capstone_dll_sha256": prior["capstone_dll_sha256"],
                 "observer_dll_sha256": digest(HERE / "native-build/Release/memory_area_symbolization_oracle.dll"),
                 "fixture_sources_sha256": {name: digest(HERE / name) for name in
                                            ("build.py", "corpus.py", "native/CMakeLists.txt", "native/observe.cpp",
                                             "adapter/memory_area_symbolization.py")}}
    freeze("source-inventory.json", inventory)
    result = {"scenarios": scenarios, "runs_per_scenario": RUNS,
              "determinism_comparison_native_calls": scenarios * RUNS, "baseline_native_calls": scenarios,
              "independent_invariant_assertions_per_pass": assertions, "observation_rows_per_pass": row_count,
              "valid_transport_variants": len(variants), "invalid_transport_cases": len(invalid),
              "recordable_cases": len(inputs),
              "finite_model_boundary": "Only explicit corpus.validate assertions are independently derived; unchecked AST visits, owner roots and weak memberships remain native regression evidence.",
              "ordering_boundary": "Registry memberships are sorted; range, callback and trace order remain exact."}
    freeze("native-results.json", result)
    print(json.dumps(result, indent=2), flush=True)


def units():
    """Return the 39 retained verification bridges, including ADR-073."""
    found = sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json"))
    assert len(found) == ADAPTERS
    return found


def legacy():
    """Reuse historical replay mechanics under this checkpoint's preservation boundary."""
    helper = load("area_retained", ROOT / "rust/context-lea-planning/verify.py")
    helper.preserve = preserve
    return helper


def retained():
    """Rebuild retained modules and freshly compare all native/Rust frozen observations."""
    run("cargo", "build", "--workspace", "--locked", "--offline", log="workspace-debug")
    helper = legacy()

    def replay(unit):
        name = unit.name.removesuffix("-unit").replace("-", "_")
        original = json.loads(run(sys.executable, __file__, "--replay", name, log="native-" + name))
        count = helper.rust_replay(unit)
        assert count == original["native"]
        print(f"Retained {name}: native/Rust {count}/{count}", flush=True)
        return name, original | {"rust": count}

    with ThreadPoolExecutor(max_workers=3) as pool:
        results = dict(pool.map(replay, units()))
    total = sum(row["rust"] for row in results.values())
    assert total == CASES
    freeze("retained-results.json", {"adapters": len(results), "native_cases": total,
                                     "rust_cases": total, "replays": results})


def measured_map():
    """Measure copied manifests/references, preserving every original recording source pin."""
    sources, crates = HERE / "native-build/map-reference", HERE / "native-build/map-crates"
    sources.mkdir(parents=True, exist_ok=True)
    provenance = {}
    for unit in units():
        target = crates / unit.name
        (target / "src").mkdir(parents=True, exist_ok=True)
        manifest = read(unit / "rust-anything.json")
        candidate = Path(manifest["root"]) / manifest["unit"]
        if not candidate.is_file():
            candidate = ROOT / "rust/reference" / manifest["unit"]
        shutil.copyfile(candidate, sources / manifest["unit"])
        manifest["root"] = str(sources)
        (target / "rust-anything.json").write_text(json.dumps(manifest, indent=2) + "\n", encoding="utf-8")
        for name in ("cases.jsonl", "recorded-from.json", "src/port.rs"):
            shutil.copyfile(unit / name, target / name)
        history = unit / ".rust-anything/diff-history.jsonl"
        if history.exists():
            (target / ".rust-anything").mkdir(exist_ok=True)
            shutil.copyfile(history, target / ".rust-anything/diff-history.jsonl")
        provenance[manifest["unit"]] = {"source": candidate.relative_to(ROOT).as_posix(),
                                         "source_sha256": digest(candidate), "manifest_sha256": digest(unit / "rust-anything.json"),
                                         "port_sha256": digest(unit / "src/port.rs")}
    args = ("rust-anything", "map", sources, "--crates", crates)
    first = json.loads(run(*args, "--json", log="map-initial"))
    for port in first["ports"]:
        if port.get("changed_upstream"):
            path = sources / port["unit"]
            content = path.read_bytes()
            path.write_bytes(content.replace(b"\r\n", b"\n") if b"\r\n" in content else content.replace(b"\n", b"\r\n"))
            provenance[port["unit"]]["line_endings_recovered_from_recording_pin"] = True
    mapped = json.loads(run(*args, "--check", "--json", log="map"))
    assert len(mapped["ports"]) == ADAPTERS and not mapped["not_ported"]
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    assert sum(port["cases"] for port in mapped["ports"]) == CASES
    freeze("measured-port-map.json", mapped)
    freeze("map-provenance.json", provenance)
    run(*args, "--write", "--check", log="map-write")
    shutil.copyfile(sources / "rust/PORT_MAP.md", HERE / "PORT_MAP.md")
    print(f"Measured map: {ADAPTERS} adapters, {CASES} cases, unchanged source pins", flush=True)


def workspace():
    """Run locked offline workspace validation without changing any production files."""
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
            assert result[name]["tests_passed"] == 703
        print(f"Workspace {name} passed", flush=True)
    freeze("workspace-results.json", result)


def lifetime():
    """Check loop-local variable lifetime without editing the already frozen model or matrix."""
    print(run(sys.executable, HERE / "lifetime.py", log="lifetime"), flush=True)


def report():
    """Seal verified evidence and current documentation without claiming a new Rust gate."""
    native_result, retained_result = read(HERE / "native-results.json"), read(HERE / "retained-results.json")
    workspace_result, mapped = read(HERE / "workspace-results.json"), read(HERE / "measured-port-map.json")
    inventory = read(HERE / "source-inventory.json")
    lifetime_result = read(HERE / "lifetime-results.json")
    assert lifetime_result["frozen_observations_sha256"] == digest(HERE / "observations.jsonl")
    assert lifetime_result["validator_sha256"] == digest(HERE / "lifetime.py")
    assert native_result["recordable_cases"] == len(read_lines(HERE / "inputs.jsonl"))
    assert retained_result["adapters"] == ADAPTERS
    assert retained_result["native_cases"] == retained_result["rust_cases"] == CASES
    assert all(row["passed"] for row in workspace_result.values())
    assert workspace_result["test"]["tests_passed"] == 703
    assert len(mapped["ports"]) == ADAPTERS and not mapped["not_ported"]
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    for name, wanted in inventory["fixture_sources_sha256"].items():
        assert digest(HERE / name) == wanted, name
    for name, wanted in inventory["sources"].items():
        assert digest(SOURCE / name) == wanted, name
    assert digest(HERE / "native-build/Release/memory_area_symbolization_oracle.dll") == inventory["observer_dll_sha256"]
    result = {"passed": True, "checkpoint": "ADR-074 callback-aware memory-area symbolization planning",
              "native": native_result, "lifetime": lifetime_result, "retained": retained_result, "workspace": workspace_result,
              "preservation": preserve(),
              "measured_map": {"adapters": ADAPTERS, "cases": CASES, "source_pins_unchanged": True},
              "production_rust_changed": False, "new_bridge_generated": False,
              "new_rust_diff_gate_or_benchmark_claimed": False}
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in
                                      ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
                                       "rust/memory-area-symbolization-plan.md", "rust/research/memory-area-symbolization-contracts.md")}
    artifacts = [path for path in HERE.rglob("*") if path.is_file()
                 and not {"before", "native-build", "logs", "__pycache__"}.intersection(path.relative_to(HERE).parts)
                 and path.name != "validation.json"]
    result["artifacts_sha256"] = {path.relative_to(HERE).as_posix(): digest(path) for path in sorted(artifacts)}
    freeze("validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "preservation", "measured_map")}), flush=True)


def main():
    """Run independent phases in separate processes so Windows DLL loads cannot block builds."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("native", "lifetime", "workspace", "retained", "map", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    preserve()
    if args.replay:
        print(json.dumps(legacy().native_replay(args.replay)))
    elif args.part:
        {"native": native, "lifetime": lifetime, "workspace": workspace, "retained": retained, "map": measured_map, "report": report}[args.part]()
    else:
        for part in ("native", "lifetime", "workspace", "retained", "map", "report"):
            print(run(sys.executable, __file__, part, log="part-" + part), flush=True)


if __name__ == "__main__":
    main()
