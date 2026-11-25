"""Freeze native BasicBlock planning while preserving the initial dirty workspace."""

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
    """Load a helper under an isolated module name; return the module."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def digest(path):
    """Return the SHA-256 fingerprint of exact file bytes."""
    return sha256(path.read_bytes()).hexdigest()


def read(path):
    """Return JSON decoded from an evidence file, including historical BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def freeze(name, value, lines=False):
    """Write new evidence once and reject any later byte change."""
    text = ("".join(json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n" for row in value)
            if lines else json.dumps(value, indent=2) + "\n")
    path = HERE / name
    if path.exists():
        assert path.read_bytes() == text.encode("utf-8"), f"Frozen evidence changed: {name}"
    else:
        path.write_text(text, encoding="utf-8", newline="\n")


def run(*args, log=None):
    """Run a checked command, retain named diagnostics and return stdout."""
    result = subprocess.run(list(map(str, args)), cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace", timeout=900)
    if log:
        path = HERE / "logs" / f"{log}.log"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(result.stdout + result.stderr, encoding="utf-8", newline="\n")
    if result.returncode:
        raise RuntimeError(f"{args}: {result.returncode}\n{(result.stdout + result.stderr)[-6000:]}")
    return result.stdout


def preserve():
    """Check initial file bytes, original source commit and retained native dependencies."""
    assert sys.version.split()[0] == "3.14.6", "Use retained isolated Python 3.14.6."
    baseline = read(HERE / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = HERE / "before" / name if name in baseline["docs"] else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    prior = read(ROOT / "rust/memory-disassembly-planning/source-inventory.json")
    lock = read(ROOT / "rust/source-lock.json")
    for name, wanted in (lock | prior["sources"]).items():
        assert digest(SOURCE / name) == wanted, name
    release = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
    for name, key in (("triton.dll", "native_dll_sha256"), ("capstone.dll", "capstone_dll_sha256")):
        assert digest(release / name) == prior[key]
        assert digest(HERE / "native-build/Release" / name) == prior[key]
    assert digest(ROOT / "rust/memory-disassembly-planning/native-build/Release/memory_disassembly_oracle.dll") == prior["observer_dll_sha256"]
    assert digest(TOOL) == read(ROOT / "rust/context-lea-integration/tool-build.json")["executable_sha256"]
    return dict(initial_files=len(baseline["files"]), unchanged_in_place=len(baseline["files"]) - len(baseline["docs"]),
                documentation_before_images=len(baseline["docs"]), production_cargo_recordings_bindings_and_historical_evidence_unchanged=True)


def native():
    """Validate source-derived transitions and freeze complete native observations and inputs."""
    facade = load("basic_block_facade", HERE / "adapter/basic_block.py")
    model = load("basic_block_model", HERE / "corpus.py")
    inputs, observations = [], []
    scenarios = checks = row_count = 0
    families, operations = Counter(), Counter()
    coverage = set()
    for request in model.workloads():
        text = model.canonical(request)
        actual = facade.scenario(text)
        parsed = json.loads(actual)
        checks += model.validate(request, parsed)
        assert all(facade.scenario(text) == actual for _ in range(RUNS)), request
        scenarios += 1
        row_count += len(parsed)
        families[request["arch"]] += 1
        operations[request["operation"]] += 1
        coverage.add((request["operation"], request["address"], request["size"]))
        case = dict(fn="scenario", args=[text])
        inputs.append(case)
        observations.append(case | dict(ok=actual))
    for operation in range(13):
        assert {address for op, address, size in coverage if op == operation} == set(range(6))
        assert {size for op, address, size in coverage if op == operation} == set(range(7))
    base_request = next(model.workloads())
    base = model.canonical(base_request)
    variants = [json.dumps(base_request, indent=2), base.replace('"arch"', '"\\u0061rch"'),
                base.replace('"size":0', '"size":-0'),
                base.replace('"size":0', '"size":999,"size":0'),
                base.replace('"size":0', '"size":NaN,"size":0'),
                base.replace('"size":0', '"size":Infinity,"size":0')]
    for text in variants:
        actual = facade.scenario(base)
        assert all(facade.scenario(text) == actual for _ in range(RUNS)), text
        case = dict(fn="scenario", args=[text])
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
    assert analysis["start_here"] == ["basic_block.py"]
    assert not analysis["dependencies"] and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    freeze("analysis.json", analysis)
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    prior = read(ROOT / "rust/memory-disassembly-planning/source-inventory.json")
    sources = dict(prior["sources"])
    for name in ("src/libtriton/arch/basicBlock.cpp", "src/libtriton/includes/triton/basicBlock.hpp",
                 "src/libtriton/bindings/python/objects/pyBasicBlock.cpp"):
        sources[name] = digest(SOURCE / name)
    compiler = Path("C:/Program Files (x86)/Microsoft Visual Studio/18/BuildTools/VC/Tools/MSVC/14.51.36231/include/vector")
    inventory = dict(commit=PIN, python_version=sys.version.split()[0], sources=sources,
                     source_lock_sha256=digest(ROOT / "rust/source-lock.json"),
                     native_dll_sha256=prior["native_dll_sha256"], capstone_dll_sha256=prior["capstone_dll_sha256"],
                     observer_dll_sha256=digest(HERE / "native-build/Release/basic_block_oracle.dll"),
                     msvc_vector=dict(path=str(compiler), sha256=digest(compiler)),
                     fixture_sources_sha256={name: digest(HERE / name) for name in
                                            ("build.py", "corpus.py", "verify.py", "native/CMakeLists.txt",
                                             "native/observe.cpp", "adapter/basic_block.py")},
                     retained_serializers_sha256={name: digest(ROOT / name) for name in
                                                 ("rust/memory-disassembly-planning/native/observe.cpp",
                                                  "rust/context-disassembly-planning/native/observe.cpp")})
    freeze("source-inventory.json", inventory)
    result = dict(scenarios=scenarios, families=dict(families), operations=dict(sorted(operations.items())),
                  baseline_native_calls=scenarios, additional_runs_per_scenario=RUNS,
                  deterministic_comparisons=scenarios * RUNS, complete_defined_rows_per_pass=row_count,
                  source_derived_checks_per_pass=checks, valid_transport_variants=len(variants),
                  invalid_transport_cases=len(invalid), recordable_cases=len(inputs),
                  model_boundary="Source-derived container transitions use complete native seed operand/effect payloads as regression inputs. All resulting rows compare without projection. Independent checks cover seed scalar fields, full physical opcode tail, constructor/add address rules, wrapping next addresses, removal and direct vector edits, endpoint errors, printing, value-isolated immediate/scalar edits, shared anchored expression comments, self-assignment and initialized destination Thumb. Arbitrary seed operand/effect implementations are not independently modeled.",
                  unmeasured="Native uninitialized copied Thumb is never queried. Only explicitly initialized non-reallocated slots are queried. Rust copied-false policy, production methods and raw mutable Vec semantics require implementation approval and direct Rust tests. No block decoding, arbitrary graph lifetime, allocator probes, stream manipulator/flush behavior, ARM execution, solver or LLVM is claimed.")
    freeze("native-results.json", result)
    print(json.dumps(result, indent=2), flush=True)


def measured_map():
    """Recheck all retained adapter recording pins without changing historical mirrors or receipts."""
    audit = ROOT / "rust/memory-disassembly-integration/native-build"
    args = ("map", audit / "map-reference", "--crates", audit / "map-crates")
    mapped = json.loads(run(TOOL, *args, "--check", "--json", log="map"))
    assert len(mapped["ports"]) == 53 and not mapped["not_ported"]
    assert sum(port["cases"] for port in mapped["ports"]) == 98381
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    freeze("measured-port-map.json", mapped)
    text = run(TOOL, *args, "--check", log="map-text")
    path = HERE / "PORT_MAP.md"
    if path.exists():
        assert path.read_bytes() == text.encode("utf-8")
    else:
        path.write_text(text, encoding="utf-8", newline="\n")
    print("Retained map: 53 adapters, 98,381 cases, recording pins unchanged; no new replay claimed", flush=True)


def report():
    """Seal this planning result without claiming new Rust implementation or gate evidence."""
    native_result = read(HERE / "native-results.json")
    inventory = read(HERE / "source-inventory.json")
    for name, wanted in inventory["fixture_sources_sha256"].items():
        assert digest(HERE / name) == wanted, name
    for name, wanted in inventory["sources"].items():
        assert digest(SOURCE / name) == wanted, name
    for name, wanted in inventory["retained_serializers_sha256"].items():
        assert digest(ROOT / name) == wanted, name
    assert digest(Path(inventory["msvc_vector"]["path"])) == inventory["msvc_vector"]["sha256"]
    assert digest(HERE / "native-build/Release/basic_block_oracle.dll") == inventory["observer_dll_sha256"]
    mapped = read(HERE / "measured-port-map.json")
    assert len(mapped["ports"]) == 53 and sum(port["cases"] for port in mapped["ports"]) == 98381
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    result = dict(passed=True, checkpoint="ADR-102 native BasicBlock value-container planning", native=native_result,
                  preservation=preserve(), retained_map=dict(adapters=53, cases=98381, unchanged_recording_pins=True),
                  validation_scope="New native observer, source-derived model, analyzer and preservation audit only. Retained Rust diff/gate, workspace test and benchmark results remain historical ADR-101 evidence; no code/Cargo changes justify rerunning them here.",
                  production_rust_changed=False, new_bridge_generated=False,
                  new_rust_diff_gate_benchmark_or_activation_claimed=False)
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in
                                      ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
                                       "rust/basic-block-plan.md", "rust/research/basic-block-contracts.md")}
    artifacts = [path for path in HERE.rglob("*") if path.is_file()
                 and not {"before", "native-build", "logs", "__pycache__"}.intersection(path.relative_to(HERE).parts)
                 and path.name != "validation.json"]
    result["artifacts_sha256"] = {path.relative_to(HERE).as_posix(): digest(path) for path in sorted(artifacts)}
    freeze("validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "preservation", "retained_map")}), flush=True)


def main():
    """Run one isolated native/map/report phase or all phases in separate subprocesses."""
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
