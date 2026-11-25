"""Verify native-only control-flow disassembly planning without resealing prior evidence."""

import argparse
from collections import Counter
from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
TOOL = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
RUNS = 10


def load(name, path):
    """Load a helper from its exact path and return the isolated module."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def digest(path):
    """Return the SHA-256 fingerprint of exact file bytes."""
    return sha256(path.read_bytes()).hexdigest()


def read(path):
    """Decode an evidence JSON file, accepting historical UTF-8 BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def freeze(name, value, lines=False):
    """Write new evidence once; reject a later attempt to change its bytes."""
    text = ("".join(json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n" for row in value)
            if lines else json.dumps(value, indent=2) + "\n")
    path = HERE / name
    if path.exists():
        assert path.read_bytes() == text.encode("utf-8"), f"Frozen evidence changed: {name}"
    else:
        path.write_text(text, encoding="utf-8", newline="\n")


def run(*args, log=None):
    """Run a checked command, save named diagnostics and return stdout."""
    result = subprocess.run(list(map(str, args)), cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace", timeout=900)
    if log:
        path = HERE / "logs" / f"{log}.log"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(result.stdout + result.stderr, encoding="utf-8", newline="\n")
    if result.returncode:
        raise RuntimeError(f"{args}: {result.returncode}\n{(result.stdout + result.stderr)[-5000:]}")
    return result.stdout


def preserve():
    """Check entry bytes, the original commit/source pins and audited native/tool dependencies."""
    assert sys.version.split()[0] == "3.14.6", "Use retained isolated Python 3.14.6."
    baseline = read(HERE / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = HERE / "before" / name if name in baseline["docs"] else ROOT / name
        assert digest(path) == wanted, f"Prior file changed: {name}"
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    prior = read(ROOT / "rust/control-flow-disassembly-planning/source-inventory.json")
    for name, wanted in (read(ROOT / "rust/source-lock.json") | prior["sources"]).items():
        assert digest(SOURCE / name) == wanted, name
    release = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(release / name) == prior[key]
        assert digest(HERE / "native-build/Release" / name) == prior[key]
    assert digest(TOOL) == read(ROOT / "rust/context-lea-integration/tool-build.json")["executable_sha256"]
    return dict(initial_files=len(baseline["files"]), unchanged_in_place=len(baseline["files"]) - len(baseline["docs"]),
                documentation_before_images=len(baseline["docs"]),
                production_cargo_recordings_generated_bindings_and_historical_evidence_unchanged=True)


def native():
    """Check native decomposition/repeats/invariants, analyze the seam and freeze future inputs."""
    facade = load("filter_decode_facade", HERE / "adapter/filter_disassembly.py")
    model = load("filter_decode_model", HERE / "corpus.py")
    inputs, observations = [], []
    scenarios = checks = row_count = 0
    families, outcomes = Counter(), Counter()
    coverage = {name: set() for name in ("arch", *facade.FIELDS)}
    for request in model.workloads():
        text = model.canonical(request)
        actual = facade.scenario(text)
        composed = facade._observer()(facade.ARCHES.index(request["arch"]),
                                      *(request[key] for key in facade.FIELDS), 1).decode("utf-8")
        assert actual == composed, ("single-decoder decomposition", request)
        parsed = json.loads(actual)
        checks += model.validate(request, parsed)
        assert all(facade.scenario(text) == actual for _ in range(RUNS)), request
        scenarios += 1
        row_count += len(parsed)
        families[request["arch"]] += 1
        for row in parsed:
            if row[0] == "result":
                outcomes["success" if row[2] else row[4]] += 1
        for key in coverage:
            coverage[key].add(request[key])
        case = dict(fn="scenario", args=[text])
        inputs.append(case)
        observations.append(case | dict(ok=actual))
    assert coverage["arch"] == set(facade.ARCHES)
    for key, limit in zip(facade.FIELDS, facade.LIMITS):
        assert coverage[key] == set(range(limit)), key
    base = dict(arch="thumb", program=14, address=0, callback=0, entry=0, filter=3)
    text = model.canonical(base)
    variants = [json.dumps(base, indent=2), text.replace('"arch"', '"\\u0061rch"'),
                text.replace('"address":0', '"address":-0'),
                text.replace('"address":0', '"address":999,"address":0'),
                text.replace('"address":0', '"address":NaN,"address":0'),
                text.replace('"address":0', '"address":Infinity,"address":0')]
    for variant in variants:
        actual = facade.scenario(text)
        assert all(facade.scenario(variant) == actual for _ in range(RUNS)), variant
        case = dict(fn="scenario", args=[variant])
        inputs.append(case)
        observations.append(case | dict(ok=actual))
    invalid = list(model.invalid_requests())
    assert len(invalid) == len(set(invalid))
    for text in invalid:
        assert all(facade.scenario(text) == facade.INVALID for _ in range(RUNS)), text
        case = dict(fn="scenario", args=[text])
        inputs.append(case)
        observations.append(case | dict(ok=facade.INVALID))
    assert len(inputs) == len({case["args"][0] for case in inputs})
    analysis = json.loads(run(TOOL, "analyze", HERE / "adapter", "--lang", "python", "--json", log="analysis"))
    assert analysis["start_here"] == ["filter_disassembly.py"]
    assert not analysis["dependencies"] and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    freeze("analysis.json", analysis)
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    prior = read(ROOT / "rust/control-flow-disassembly-planning/source-inventory.json")
    inventory = dict(commit=PIN, python_version=sys.version.split()[0], sources=prior["sources"],
                     source_lock_sha256=digest(ROOT / "rust/source-lock.json"),
                     native_dll_sha256=prior["native_dll_sha256"], capstone_dll_sha256=prior["capstone_dll_sha256"],
                     observer_dll_sha256=digest(HERE / "native-build/Release/filter_disassembly_oracle.dll"),
                     tool_sha256=digest(TOOL),
                     fixture_sources_sha256={name: digest(HERE / name) for name in
                                            ("build.py", "corpus.py", "verify.py", "native/CMakeLists.txt",
                                             "native/observe.cpp", "adapter/filter_disassembly.py")},
                     retained_serializers_sha256={name: digest(ROOT / name) for name in
                                                 ("rust/memory-disassembly-planning/native/observe.cpp",
                                                  "rust/context-disassembly-planning/native/observe.cpp",
                                                  "rust/control-flow-disassembly-planning/corpus.py")})
    for name in ("src/libtriton/context/context.cpp", "src/libtriton/arch/architecture.cpp",
                 "src/libtriton/includes/triton/context.hpp", "src/libtriton/includes/triton/architecture.hpp"):
        inventory["sources"][name] = digest(SOURCE / name)
    freeze("source-inventory.json", inventory)
    result = dict(scenarios=scenarios, families=dict(families), outcomes=dict(outcomes),
                  full_output_single_decoder_compositions=scenarios, additional_runs_per_scenario=RUNS,
                  deterministic_comparisons=scenarios * RUNS, complete_defined_rows_per_pass=row_count,
                  source_derived_checks_per_pass=checks,
                  dimension_coverage={key: sorted(values) for key, values in coverage.items()},
                  valid_transport_variants=len(variants), invalid_transport_cases=len(invalid), recordable_cases=len(inputs),
                  model_boundary="Every complete native filtered-overload output equals a separately written outer loop using the same native CPU decoder and filter fixture. Python independently models full defined vector edits, cursor isolation from edited labels/sizes, true-stop polarity, null-filter precedence, display/endpoints, error results, sparse memory and live PC/mode persistence. The retained stop-filter checker additionally covers captured fetch timing for filter 3. Decoded payloads, IT and nested decoder results remain native regression evidence. No complete comparison or recorded row is masked.",
                  unmeasured="No production Rust/scoped API, copied-false Thumb equivalence for undefined native fields, allocator exhaustion, arbitrary opcodes/graphs, alias mutation, active lifecycle/donor replacement, ARM execution/IR, solver or LLVM claim.")
    freeze("native-results.json", result)
    print(json.dumps({key: result[key] for key in ("scenarios", "families", "deterministic_comparisons",
                                                 "complete_defined_rows_per_pass", "source_derived_checks_per_pass", "recordable_cases")}), flush=True)


def measured_map():
    """Recheck retained recording pins in existing mirrors without changing their receipts."""
    audit = ROOT / "rust/control-flow-disassembly-integration/native-build"
    args = ("map", audit / "map-reference", "--crates", audit / "map-crates")
    mapped = json.loads(run(TOOL, *args, "--check", "--json", log="map"))
    assert len(mapped["ports"]) == 56 and not mapped["not_ported"]
    assert sum(port["cases"] for port in mapped["ports"]) == 106090
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    freeze("measured-port-map.json", mapped)
    text = run(TOOL, *args, "--check", log="map-text")
    path = HERE / "PORT_MAP.md"
    if path.exists():
        assert path.read_bytes() == text.encode("utf-8")
    else:
        path.write_text(text, encoding="utf-8", newline="\n")
    print("Retained map: 56 adapters, 106,090 cases, recording pins unchanged; no new replay claimed", flush=True)


def report():
    """Seal planning evidence and document fingerprints without claiming a new Rust port."""
    inventory = read(HERE / "source-inventory.json")
    for name, wanted in inventory["fixture_sources_sha256"].items():
        assert digest(HERE / name) == wanted, name
    for name, wanted in inventory["retained_serializers_sha256"].items():
        assert digest(ROOT / name) == wanted, name
    for name, wanted in inventory["sources"].items():
        assert digest(SOURCE / name) == wanted, name
    assert digest(HERE / "native-build/Release/filter_disassembly_oracle.dll") == inventory["observer_dll_sha256"]
    mapped = read(HERE / "measured-port-map.json")
    assert len(mapped["ports"]) == 56 and sum(port["cases"] for port in mapped["ports"]) == 106090
    result = dict(passed=True, checkpoint="ADR-108 native Context mutable-filter memory disassembly planning",
                  native=read(HERE / "native-results.json"), preservation=preserve(),
                  retained_map=dict(adapters=56, cases=106090, unchanged_recording_pins=True),
                  validation_scope="New native observer, full native single-decoder decomposition, Python invariants, analyzer, retained map-pin check and preservation audit only. Previous Rust diffs/gates/workspace tests/benchmarks remain historical ADR-107 evidence; unchanged production/Cargo does not justify repeating them.",
                  production_rust_changed=False, new_bridge_generated=False,
                  new_rust_diff_gate_benchmark_shadow_or_activation_claimed=False)
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in
                                      ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
                                       "rust/filter-disassembly-plan.md", "rust/research/filter-disassembly-contracts.md")}
    artifacts = [path for path in HERE.rglob("*") if path.is_file()
                 and not {"before", "native-build", "logs", "__pycache__"}.intersection(path.relative_to(HERE).parts)
                 and path.name != "validation.json"]
    result["artifacts_sha256"] = {path.relative_to(HERE).as_posix(): digest(path) for path in sorted(artifacts)}
    freeze("validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "preservation", "retained_map")}), flush=True)


def main():
    """Run a native/map/report phase, or run all three in separate processes."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("native", "map", "report"))
    args = parser.parse_args()
    preserve()
    if args.part:
        {"native": native, "map": measured_map, "report": report}[args.part]()
    else:
        for part in ("native", "map", "report"):
            print(run(sys.executable, __file__, part, log="part-" + part), flush=True)


if __name__ == "__main__":
    main()
