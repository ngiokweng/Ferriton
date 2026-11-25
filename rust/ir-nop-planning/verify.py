"""Verify native IR/NOP planning, retained source pins and the dirty entry boundary."""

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
    """Load and return one helper by its absolute source path."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def digest(path):
    """Return the SHA-256 of exact file bytes."""
    return sha256(path.read_bytes()).hexdigest()


def read(path):
    """Decode one evidence JSON document, accepting historical BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def freeze(name, value, lines=False):
    """Create evidence once and reject any later byte change."""
    text = ("".join(json.dumps(row, sort_keys=True, separators=(",", ":")) + "\n" for row in value)
            if lines else json.dumps(value, indent=2) + "\n")
    path = HERE / name
    if path.exists():
        assert path.read_bytes() == text.encode("utf-8"), f"Frozen evidence changed: {name}"
    else:
        path.write_text(text, encoding="utf-8", newline="\n")


def run(*args, log=None):
    """Run a checked command and return stdout, retaining named diagnostics."""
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
    """Validate pre-existing files, the clean original and audited native/tool dependencies."""
    assert sys.version.split()[0] == "3.14.6", "Use retained isolated Python 3.14.6."
    baseline = read(HERE / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = HERE / "before" / name if name in baseline["docs"] else ROOT / name
        assert digest(path) == wanted, f"Prior file changed: {name}"
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    prior = read(ROOT / "rust/filter-disassembly-planning/source-inventory.json")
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
    """Compare complete native calls with a source-derived decomposition and freeze inputs."""
    facade = load("ir_nop_facade", HERE / "adapter/ir_nop.py")
    model = load("ir_nop_corpus", HERE / "corpus.py")
    inputs, observations = [], []
    scenarios = checks = row_count = 0
    families, outcomes = Counter(), Counter()
    coverage = {key: set() for key in ("arch", *model.FIELDS)}
    observe = facade._observer()
    for request in model.workloads():
        text = model.canonical(request)
        actual = facade.scenario(text)
        assert actual.startswith("["), (request, actual)
        args = (model.ARCHES.index(request["arch"]), *(request[key] for key in model.FIELDS))
        composed = observe(*args, 1).decode("utf-8")
        assert actual == composed, (request, "full native decomposition mismatch")
        for _ in range(RUNS):
            assert actual == facade.scenario(text), (request, "native run differs")
        rows = json.loads(actual)
        checks += model.validate(request, rows)
        scenarios += 1
        row_count += len(rows)
        families[request["arch"]] += 1
        for key in coverage:
            coverage[key].add(request[key])
        for row in rows:
            if row[0] == "status": outcomes[str(row[3]) if row[2] else row[4]] += 1
        inputs.append(dict(fn="scenario", args=[text]))
        observations.append(dict(fn="scenario", args=[text], result=actual))
        if scenarios % 400 == 0:
            print(f"Checked {scenarios} full native scenarios and ten repeats each", flush=True)
    variants = []
    example = dict(arch="arm32", entry=1, modes=3, seed=7, address=4, callback=5, shape=3)
    expected = facade.scenario(model.canonical(example))
    variants.extend((json.dumps(example), json.dumps(example, indent=2), json.dumps(example, ensure_ascii=True),
                     model.canonical(example).replace('"arm32"', '"\\u0061rm32"'),
                     '{"arch":"thumb",' + model.canonical(example)[1:]))
    for text in variants:
        assert facade.scenario(text) == expected
    invalid = list(model.invalid_requests())
    for text in invalid:
        assert facade.scenario(text) == facade.INVALID, text
    for text in variants + invalid:
        inputs.append(dict(fn="scenario", args=[text]))
        observations.append(dict(fn="scenario", args=[text], result=facade.scenario(text)))
    # Freeze only after the full finite matrix passes; failed diagnostics never become recordings.
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    analysis = json.loads(run(TOOL, "analyze", HERE / "adapter", "--lang", "python", "--json", log="analyze"))
    assert analysis["start_here"] == ["ir_nop.py"]
    freeze("analysis.json", analysis)
    source_names = ["src/libtriton/context/context.cpp", "src/libtriton/arch/irBuilder.cpp",
                    "src/libtriton/arch/instruction.cpp", "src/libtriton/arch/arm/arm32/arm32Cpu.cpp",
                    "src/libtriton/arch/arm/arm32/arm32Semantics.cpp",
                    "src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp",
                    "src/libtriton/engines/symbolic/symbolicEngine.cpp",
                    "src/libtriton/engines/taint/taintEngine.cpp"]
    prior = read(ROOT / "rust/filter-disassembly-planning/source-inventory.json")
    inventory = dict(commit=PIN, sources={name: digest(SOURCE / name) for name in source_names},
                     native_dll_sha256=prior["native_dll_sha256"], capstone_dll_sha256=prior["capstone_dll_sha256"],
                     observer_dll_sha256=digest(HERE / "native-build/Release/ir_nop_oracle.dll"),
                     fixture_sources_sha256={name: digest(HERE / name) for name in
                                             ("native/CMakeLists.txt", "native/observe.cpp", "adapter/ir_nop.py", "corpus.py", "verify.py", "build.py")},
                     retained_serializer_sha256=digest(ROOT / "rust/context-disassembly-planning/native/observe.cpp"))
    freeze("source-inventory.json", inventory)
    result = dict(scenarios=scenarios, families=dict(families), outcomes=dict(outcomes),
                  full_native_decompositions=scenarios, additional_runs_per_scenario=RUNS,
                  deterministic_comparisons=scenarios * RUNS, complete_defined_rows_per_pass=row_count,
                  source_derived_checks_per_pass=checks, dimension_coverage={key: sorted(v) for key, v in coverage.items()},
                  valid_transport_variants=len(variants), invalid_transport_cases=len(invalid), recordable_cases=len(inputs),
                  model_boundary="Full complete native outputs equal a source-derived IR/NOP decomposition sharing native decode, LEA, expression allocation, CPU/AST primitives and serializers. Python checks every complete attempt, guard distinction, wrapping next labels and path absence; successful attempts check fault values, effect clearing, preserved metadata and sticky instruction taint. Hook-free NOP cases additionally check physical/symbolic PC arithmetic, mode switch, taint clearing and cleanup/concretization. Callback-error partial states, decoded payloads, LEA AST and graph serialization remain native regression evidence. No row is masked.",
                  unmeasured="No Rust implementation, bridge recording, gate, benchmark, nested execution, full ISA dispatch, allocator exhaustion or whole-library completion claim.")
    freeze("native-results.json", result)
    print(json.dumps(result), flush=True)


def measured_map():
    """Check the retained 57-adapter mirrors without editing historical receipts."""
    audit = ROOT / "rust/filter-disassembly-integration/native-build"
    args = ("map", audit / "map-reference", "--crates", audit / "map-crates")
    mapped = json.loads(run(TOOL, *args, "--check", "--json", log="map"))
    assert len(mapped["ports"]) == 57 and not mapped["not_ported"]
    assert sum(port["cases"] for port in mapped["ports"]) == 109808
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    freeze("measured-port-map.json", mapped)
    text = run(TOOL, *args, "--check", log="map-text")
    path = HERE / "PORT_MAP.md"
    if path.exists():
        assert path.read_bytes() == text.encode("utf-8")
    else:
        path.write_text(text, encoding="utf-8", newline="\n")
    print("Retained map: 57 adapters, 109808 cases, unchanged recording pins; no new Rust replay claimed", flush=True)


def report():
    """Seal planning evidence and tracking document fingerprints after validation."""
    inventory = read(HERE / "source-inventory.json")
    for name, wanted in inventory["fixture_sources_sha256"].items():
        assert digest(HERE / name) == wanted, name
    for name, wanted in inventory["sources"].items():
        assert digest(SOURCE / name) == wanted, name
    assert digest(ROOT / "rust/context-disassembly-planning/native/observe.cpp") == inventory["retained_serializer_sha256"]
    assert digest(HERE / "native-build/Release/ir_nop_oracle.dll") == inventory["observer_dll_sha256"]
    mapped = read(HERE / "measured-port-map.json")
    assert len(mapped["ports"]) == 57 and sum(port["cases"] for port in mapped["ports"]) == 109808
    result = dict(passed=True, checkpoint="ADR-110 native NOP/common IR planning", native=read(HERE / "native-results.json"),
                  preservation=preserve(), retained_map=dict(adapters=57, cases=109808, unchanged_recording_pins=True),
                  validation_scope="New native observer/decomposition/repeats, bounded Python invariants, analyzer, retained map-pin check and preservation audit. Earlier Rust gates/diffs/bench/workspace checks remain historical ADR-109 evidence.",
                  production_rust_changed=False, new_bridge_generated=False, new_rust_diff_gate_benchmark_shadow_or_activation_claimed=False)
    names = ("rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/ir-nop-plan.md", "rust/research/ir-nop-contracts.md")
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in names}
    artifacts = [path for path in HERE.rglob("*") if path.is_file()
                 and not {"before", "native-build", "logs", "__pycache__"}.intersection(path.relative_to(HERE).parts)
                 and path.name != "validation.json"]
    result["artifacts_sha256"] = {path.relative_to(HERE).as_posix(): digest(path) for path in sorted(artifacts)}
    freeze("validation.json", result)
    print(json.dumps({key: result[key] for key in ("passed", "checkpoint", "preservation", "retained_map")}), flush=True)


def main():
    """Run native, map or report validation, or each in a separate process."""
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
