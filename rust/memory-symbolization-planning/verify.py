"""Freeze the ADR-072 memory-symbolization plan without changing prior evidence."""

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
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
RUNS = 10


def load(name, path):
    """Load a retained helper under a distinct module name."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def digest(path):
    """Return the SHA-256 of exact file bytes."""
    return sha256(path.read_bytes()).hexdigest()


def read(path):
    """Read JSON with support for historical Windows BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def read_lines(path):
    """Read LF-delimited JSON evidence without splitting Unicode line characters."""
    return [json.loads(line) for line in path.read_text(encoding="utf-8").split("\n") if line]


def freeze(name, value, lines=False):
    """Write evidence once and reject different contents on subsequent runs."""
    text = ("".join(json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n" for row in value)
            if lines else json.dumps(value, indent=2) + "\n")
    path = HERE / name
    if path.exists():
        assert path.read_bytes() == text.encode("utf-8"), f"Frozen evidence changed: {name}"
    else:
        path.write_text(text, encoding="utf-8", newline="\n")


def run(*args, log=None):
    """Run a checked process, keeping complete diagnostics in this checkpoint."""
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
    """Check the initial dirty workspace, source lock, pin and native binary identity."""
    assert sys.version.split()[0] == "3.14.6", "Use the retained isolated Python 3.14.6 runtime."
    baseline = read(HERE / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = HERE / "before" / name if name in baseline["docs"] else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    lock = read(ROOT / "rust/source-lock.json")
    prior = read(ROOT / "rust/register-symbolization-planning/source-inventory.json")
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
    """Repeat native traces and check independent finite invariants before freezing them."""
    facade = load("symbolization_facade", HERE / "adapter/memory_symbolization.py")
    corpus = load("symbolization_corpus", HERE / "corpus.py")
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
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json", log="analysis"))
    assert analysis["start_here"] == ["memory_symbolization.py"]
    assert not analysis["dependencies"] and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    freeze("analysis.json", analysis)
    prior = read(ROOT / "rust/register-symbolization-planning/source-inventory.json")
    sources = read(ROOT / "rust/source-lock.json") | prior["sources"]
    sources["src/libtriton/arch/memoryAccess.cpp"] = digest(SOURCE / "src/libtriton/arch/memoryAccess.cpp")
    inventory = {"commit": PIN, "python_version": sys.version.split()[0],
                 "sources": sources, "source_lock_sha256": digest(ROOT / "rust/source-lock.json"),
                 "native_dll_sha256": prior["native_dll_sha256"], "capstone_dll_sha256": prior["capstone_dll_sha256"],
                 "observer_dll_sha256": digest(HERE / "native-build/Release/memory_symbolization_oracle.dll"),
                 "fixture_sources_sha256": {name: digest(HERE / name) for name in
                                            ("build.py", "corpus.py", "native/CMakeLists.txt", "native/observe.cpp",
                                             "adapter/memory_symbolization.py")}}
    freeze("source-inventory.json", inventory)
    result = {"scenarios": scenarios, "runs_per_scenario": RUNS,
              "determinism_comparison_native_calls": scenarios * RUNS,
              "baseline_native_calls": scenarios,
              "independent_invariant_assertions_per_pass": assertions,
              "observation_rows_per_pass": row_count, "valid_transport_variants": len(variants),
              "invalid_transport_cases": len(invalid), "recordable_cases": len(inputs),
              "finite_model_boundary": "Only corpus.validate assertions are independently derived; intermediate AST traversal and other unchecked fields remain native regression evidence.",
              "ordering_boundary": "Native unordered registries are observed by sorted ID membership; callback and trace order are exact."}
    freeze("native-results.json", result)
    print(json.dumps(result, indent=2), flush=True)


def units():
    """Return all 38 retained verification bridges, including ADR-071."""
    found = sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json"))
    assert len(found) == 38
    return found


def legacy():
    """Reuse frozen replay logic with only this checkpoint's preservation boundary."""
    helper = load("symbolization_retained", ROOT / "rust/context-lea-planning/verify.py")
    helper.preserve = preserve
    return helper


def retained():
    """Rebuild existing bridges and freshly replay every native and Rust recording."""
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
    assert total == 47451
    freeze("retained-results.json", {"adapters": len(results), "native_cases": total,
                                     "rust_cases": total, "replays": results})


def measured_map():
    """Measure isolated source/manifest copies, preserving original recordings and roots."""
    sources = HERE / "native-build/map-reference"
    crates = HERE / "native-build/map-crates"
    sources.mkdir(parents=True, exist_ok=True)
    provenance = {}
    for unit in units():
        target = crates / unit.name
        (target / "src").mkdir(parents=True, exist_ok=True)
        manifest = read(unit / "rust-anything.json")
        original_root = manifest["root"]
        candidate = Path(original_root) / manifest["unit"]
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
    assert len(mapped["ports"]) == 38 and not mapped["not_ported"]
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    assert sum(port["cases"] for port in mapped["ports"]) == 47451
    freeze("measured-port-map.json", mapped)
    freeze("map-provenance.json", provenance)
    run(*args, "--write", "--check", log="map-write")
    shutil.copyfile(sources / "rust/PORT_MAP.md", HERE / "PORT_MAP.md")
    print("Measured map: 38 adapters, 47,451 cases, unchanged source pins", flush=True)


def workspace():
    """Check the unchanged workspace with locked, offline Cargo commands."""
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
            assert result[name]["tests_passed"] == 690
        print(f"Workspace {name} passed", flush=True)
    freeze("workspace-results.json", result)


def extras():
    """Run supplemental native evidence in its own DLL-loading process."""
    print(run(sys.executable, HERE / "extras/verify.py", log="extras"), flush=True)


def array_width():
    """Run callback-supplied array-sort witnesses in a separate process."""
    print(run(sys.executable, HERE / "array-width/verify.py", log="array-width"), flush=True)


def report():
    """Seal current evidence and documents without claiming an implementation gate."""
    native_result = read(HERE / "native-results.json")
    retained_result = read(HERE / "retained-results.json")
    workspace_result = read(HERE / "workspace-results.json")
    mapped = read(HERE / "measured-port-map.json")
    inventory = read(HERE / "source-inventory.json")
    supplemental = read(HERE / "extras/results.json")
    width_evidence = read(HERE / "array-width/results.json")
    assert native_result["recordable_cases"] == len(read_lines(HERE / "inputs.jsonl"))
    assert retained_result["adapters"] == 38
    assert retained_result["native_cases"] == retained_result["rust_cases"] == 47451
    assert all(row["passed"] for row in workspace_result.values())
    assert workspace_result["test"]["tests_passed"] == 690
    assert len(mapped["ports"]) == 38 and not mapped["not_ported"]
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    for name, wanted in inventory["fixture_sources_sha256"].items():
        assert digest(HERE / name) == wanted, name
    for name, wanted in inventory["sources"].items():
        assert digest(SOURCE / name) == wanted, name
    assert digest(HERE / "native-build/Release/memory_symbolization_oracle.dll") == inventory["observer_dll_sha256"]
    assert supplemental["scenarios"] == len(read_lines(HERE / "extras/observations.jsonl")) == 256
    assert supplemental["frozen_fixture_sha256"] == digest(HERE / "native/observe.cpp")
    for name, wanted in supplemental["sources_sha256"].items():
        assert digest(HERE / "extras" / name) == wanted, name
    assert digest(HERE / "native-build/extras/Release/memory_supplement_oracle.dll") == supplemental["observer_dll_sha256"]
    assert width_evidence["scenarios"] == len(read_lines(HERE / "array-width/observations.jsonl")) == 32
    assert width_evidence["frozen_fixture_sha256"] == digest(HERE / "native/observe.cpp")
    for name, wanted in width_evidence["sources_sha256"].items():
        assert digest(HERE / "array-width" / name) == wanted, name
    assert digest(HERE / "native-build/array-width/Release/memory_array_width_oracle.dll") == width_evidence["observer_dll_sha256"]
    result = {"passed": True, "checkpoint": "ADR-072 callback-aware memory symbolization planning",
              "native": native_result, "supplemental_native": supplemental,
              "array_width_native": width_evidence, "retained": retained_result,
              "workspace": workspace_result, "preservation": preserve(),
              "measured_map": {"adapters": 38, "cases": 47451, "source_pins_unchanged": True},
              "production_rust_changed": False, "new_bridge_generated": False,
              "new_rust_diff_gate_or_benchmark_claimed": False}
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in
                                      ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
                                       "rust/memory-symbolization-plan.md", "rust/research/memory-symbolization-contracts.md")}
    artifacts = [path for path in HERE.rglob("*") if path.is_file()
                 and not {"before", "native-build", "logs", "__pycache__"}.intersection(path.relative_to(HERE).parts)
                 and path.name != "validation.json"]
    result["artifacts_sha256"] = {path.relative_to(HERE).as_posix(): digest(path) for path in sorted(artifacts)}
    freeze("validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "preservation", "measured_map")}), flush=True)


def main():
    """Keep builds, DLL-loaded replay and final sealing in separate processes."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("native", "extras", "array-width", "workspace", "retained", "map", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    preserve()
    if args.replay:
        print(json.dumps(legacy().native_replay(args.replay)))
    elif args.part:
        {"native": native, "extras": extras, "array-width": array_width, "workspace": workspace,
         "retained": retained, "map": measured_map, "report": report}[args.part]()
    else:
        for part in ("native", "extras", "array-width", "workspace", "retained", "map", "report"):
            print(run(sys.executable, __file__, part, log="part-" + part), flush=True)


if __name__ == "__main__":
    main()
