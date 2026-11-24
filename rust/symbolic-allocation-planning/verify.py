"""Freeze and independently validate the source-pinned allocation plan evidence."""

from hashlib import sha256
import importlib.util
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
RUNS = 10


def load(name, path):
    """Load a fixture module under a unique name."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def digest(path):
    """Hash a file's exact bytes."""
    return sha256(path.read_bytes()).hexdigest()


def read(path):
    """Decode JSON while tolerating historic Windows BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def compact(value):
    """Serialize stable JSON without changing array order."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def freeze(name, value, lines=False):
    """Write evidence once, rejecting changes on later verification runs."""
    content = ("".join(compact(row) + "\n" for row in value) if lines
               else json.dumps(value, indent=2) + "\n").encode("utf-8")
    path = HERE / name
    if path.exists():
        assert path.read_bytes() == content, f"Frozen evidence changed: {name}"
    else:
        path.write_bytes(content)


def run(*args):
    """Run a checked command and include its diagnostics on failure."""
    result = subprocess.run(list(map(str, args)), cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace", timeout=1800)
    if result.returncode:
        raise RuntimeError(f"{args}: {result.returncode}\n{(result.stdout + result.stderr)[-6500:]}")
    return result.stdout


def preserve():
    """Check all pre-existing artifacts and the pinned source/binary boundary."""
    assert sys.version_info[:2] == (3, 14), "Use the retained isolated Python 3.14 runtime."
    baseline = read(HERE / "baseline.json")
    docs = set(baseline["docs"])
    for name, wanted in baseline["files"].items():
        path = HERE / "before" / name if name in docs else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    lock = read(ROOT / "rust/source-lock.json")
    prior = read(ROOT / "rust/instruction-expression-planning/source-inventory.json")
    source_names = (
        "src/libtriton/context/context.cpp",
        "src/libtriton/engines/symbolic/symbolicEngine.cpp",
        "src/libtriton/engines/symbolic/symbolicSimplification.cpp",
        "src/libtriton/engines/symbolic/symbolicExpression.cpp",
        "src/libtriton/callbacks/callbacks.cpp",
        "src/libtriton/arch/instruction.cpp",
        "src/libtriton/includes/triton/callbacks.hpp",
        "src/libtriton/includes/triton/context.hpp",
        "src/libtriton/includes/triton/symbolicEngine.hpp",
    )
    sources = {name: digest(SOURCE / name) for name in source_names}
    for name, wanted in (lock | sources).items():
        assert digest(SOURCE / name) == wanted, name
    assert sys.version.split()[0] == prior["python_version"]
    triton = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release/triton.dll"
    capstone = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release/capstone.dll"
    assert digest(triton) == prior["native_dll_sha256"]
    inventory = {
        "commit": PIN,
        "python_version": sys.version.split()[0],
        "source_lock_entries": len(lock),
        "sources": sources,
        "native_dll_sha256": digest(triton),
        "capstone_dll_sha256": digest(capstone),
        "observer_dll_sha256": digest(HERE / "native-build/Release/symbolic_allocation_oracle.dll"),
        "fixture_sources": {
            name: digest(HERE / name)
            for name in ("adapter/symbolic_allocation.py", "corpus.py", "build.py",
                         "native/CMakeLists.txt", "native/observe.cpp")
        },
    }
    freeze("source-inventory.json", inventory)
    return {"prior_files_preserved": len(baseline["files"]) - len(docs),
            "documentation_before_images": len(docs), "source_lock_entries": len(lock),
            "production_rust_and_manifests_unchanged": True}


def native():
    """Repeat native observations and freeze exact inputs and outputs."""
    assert sys.version_info[:2] == (3, 14)
    facade = load("allocation_facade", HERE / "adapter/symbolic_allocation.py")
    corpus = load("allocation_corpus", HERE / "corpus.py")
    inputs, observations = [], []
    observed_rows = 0
    scenarios = 0
    for request in corpus.workloads():
        text = corpus.canonical(request)
        first = None
        scenarios += 1
        for _ in range(RUNS):
            actual = facade.scenario(text)
            result = json.loads(actual)
            checks = corpus.validate(request, result)
            if first is None:
                first = actual
            assert actual == first, ("Nondeterministic native observation", request)
            if _ == 0:
                observed_rows += checks
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": first})
    invalid = list(corpus.invalid_requests())
    for text in invalid:
        expected = facade.INVALID
        assert all(facade.scenario(text) == expected for _ in range(RUNS)), text
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": expected})
    assert len(inputs) == len({row["args"][0] for row in inputs}), "Duplicate frozen inputs"
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json"))
    assert analysis["start_here"] == ["symbolic_allocation.py"]
    assert not analysis["dependencies"] and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    freeze("analysis.json", analysis)
    result = {
        "native_scenarios": scenarios,
        "runs_per_scenario": RUNS,
        "native_calls": RUNS * scenarios,
        "observation_rows_per_pass": observed_rows,
        "architectures": list(corpus.ARCHES),
        "operations": list(corpus.OPERATIONS),
        "modes": list(corpus.MODES),
        "invalid_transport_cases": len(invalid),
        "recordable_cases": len(inputs),
        "native_results_deterministic": True,
        "independent_invariants": "ID reservation/publication order, weak-owner visibility, callback order, partial failure state, and instruction attachment order are derived in corpus.validate; complete native rows remain regression evidence.",
    }
    freeze("native-results.json", result)
    print(json.dumps(result, indent=2), flush=True)


def main():
    """Run all read-only planning checks and frozen native observations."""
    preserved = preserve()
    native()
    validation = {"passed": True, "checkpoint": "ADR-066 automatic symbolic allocation planning",
                  "preservation": preserved, "native": read(HERE / "native-results.json"),
                  "analysis": read(HERE / "analysis.json")["summary"]}
    freeze("validation.json", validation)
    print(json.dumps(validation, indent=2))


if __name__ == "__main__":
    main()
