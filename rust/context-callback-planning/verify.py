"""Freeze and verify the native Context callback contract before the Rust port."""

from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import json
from pathlib import Path
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
ORIGINAL = ROOT.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
DLL = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release/triton.dll"
RUNS = 10
SOURCES = (
    "src/libtriton/callbacks/callbacks.cpp",
    "src/libtriton/includes/triton/callbacks.hpp",
    "src/libtriton/includes/triton/callbacksEnums.hpp",
    "src/libtriton/includes/triton/comparableFunctor.hpp",
    "src/libtriton/context/context.cpp",
    "src/libtriton/includes/triton/context.hpp",
    "src/libtriton/arch/architecture.cpp",
    "src/libtriton/arch/arm/arm32/arm32Cpu.cpp",
    "src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp",
    "src/libtriton/arch/memoryAccess.cpp",
    "src/libtriton/engines/symbolic/symbolicEngine.cpp",
    "src/libtriton/bindings/python/objects/pyTritonContext.cpp",
    "src/testers/unittests/test_execCallbacks.py",
    "src/testers/unittests/test_im_callback.py",
)

sys.path.insert(0, str(HERE / "adapter"))
from context_callback import INVALID, scenario
from corpus import expected, invalid_requests, workloads


def run(*args):
    result = subprocess.run(args, cwd=ROOT, capture_output=True, encoding="utf-8", timeout=300)
    if result.returncode:
        raise RuntimeError(f"{args!r}: {result.returncode}\n{(result.stdout + result.stderr)[-5000:]}")
    return result.stdout


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def compact(data):
    return json.dumps(data, separators=(",", ":"), sort_keys=True)


def freeze(name, data, lines=False):
    text = "".join(compact(row) + "\n" for row in data) if lines else json.dumps(data, indent=2) + "\n"
    path = HERE / name
    if path.exists():
        assert path.read_text(encoding="utf-8") == text, f"Frozen evidence changed: {name}"
    else:
        path.write_text(text, encoding="utf-8", newline="\n")


def preserve(baseline):
    for name, value in baseline["files"].items():
        current = HERE / "before" / name if name in baseline["docs"] else ROOT / name
        assert digest(current) == value, f"Preexisting artifact changed: {name}"


def replay(port):
    name = port["unit"]
    unit = name.removesuffix(".py").replace("_", "-")
    native = int(run(sys.executable, ROOT / "rust/symbolic-array-memory-planning/verify.py", "--replay", unit))
    diff = json.loads(run("rust-anything", "diff", port["crate"], "--json"))
    assert native == port["cases"] == diff["total"] == diff["passed"], (name, diff)
    assert not (diff["failed"] or diff["missing"] or diff["mismatches"]), name
    print(f"{unit}: native and Rust {native}/{native}", flush=True)
    return name, {"native": native, "rust": diff["passed"]}


def main():
    baseline = json.loads((HERE / "baseline.json").read_text(encoding="utf-8"))
    preserve(baseline)
    native_status = run("git", "-C", ORIGINAL, "status", "--porcelain=v1")
    assert run("git", "-C", ORIGINAL, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", ORIGINAL, "status", "--porcelain=v1", "-uno")
    lock = json.loads((ROOT / "rust/source-lock.json").read_text(encoding="utf-8"))
    assert all(digest(ORIGINAL / file) == value for file, value in lock.items())
    assert digest(DLL) == digest(HERE / "native-build/Release/triton.dll")

    inputs, observations = [], []
    families = Counter()
    observation_rows = 0
    for req in workloads():
        request = compact(req)
        output = scenario(request)
        assert all(scenario(request) == output for _ in range(RUNS - 1)), req
        observed = json.loads(output)
        wanted = expected(req)
        assert compact(observed) == compact(wanted), (req, observed, wanted)
        observation_rows += len(wanted)
        families[req["family"]] += 1
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append({**case, "ok": output})
    invalid = list(invalid_requests(compact))
    for request in invalid:
        assert all(scenario(request) == INVALID for _ in range(RUNS)), request
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append({**case, "ok": INVALID})
    assert len({case["args"][0] for case in inputs}) == len(inputs)
    print(f"Native: {sum(families.values())} scenarios and {len(invalid)} invalid requests x {RUNS}", flush=True)

    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json"))
    unit, = analysis["units"]
    assert analysis["start_here"] == ["context_callback.py"]
    assert unit["bridgeable"] == 1 and unit["status"] == "ready" and unit["bridge"] == "pyo3"
    assert not analysis["dependencies"] and not analysis["summary"]["keep"] and not analysis["summary"]["blocked"]
    port_map = json.loads(run("rust-anything", "map", ROOT / "rust/reference", "--crates", ROOT / "rust", "--check", "--json"))
    assert len(port_map["ports"]) == 28 and not port_map["not_ported"]
    with ThreadPoolExecutor(max_workers=4) as pool:
        retained = dict(pool.map(replay, port_map["ports"]))
    preserve(baseline)
    assert run("git", "-C", ORIGINAL, "status", "--porcelain=v1") == native_status

    inventory = {"commit": PIN, "native_dll_sha256": digest(DLL),
                 "sources": {name: digest(ORIGINAL / name) for name in SOURCES}}
    summary = {
        "passed": True,
        "checkpoint": "ADR-052 ARM Context concrete callback native planning",
        "native_scenarios": sum(families.values()),
        "invalid_requests": len(invalid),
        "identical_native_runs_per_request": RUNS,
        "observation_rows_checked_per_pass": observation_rows,
        "families": dict(families),
        "retained_adapters": len(retained),
        "retained_native_cases": sum(row["native"] for row in retained.values()),
        "retained_rust_cases": sum(row["rust"] for row in retained.values()),
        "prior_files_preserved": len(baseline["files"]) - len(baseline["docs"]),
        "prior_docs_archived": len(baseline["docs"]),
        "source_lock_entries": len(lock),
    }
    assert summary["retained_native_cases"] == summary["retained_rust_cases"] == 33124
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    freeze("analysis.json", analysis)
    freeze("source-inventory.json", inventory)
    freeze("validation.json", {**summary, "prior_replays": dict(sorted(retained.items())),
                               "artifacts_sha256": {name: digest(HERE / name) for name in (
                                   "adapter/context_callback.py", "analysis.json", "baseline.json", "corpus.py",
                                   "inputs.jsonl", "native/CMakeLists.txt", "native/observe.cpp",
                                   "observations.jsonl", "source-inventory.json", "verify.py")}})
    print(json.dumps(summary, indent=2))


if __name__ == "__main__":
    main()
