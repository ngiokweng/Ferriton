"""Freeze source-pinned native planning evidence and replay all retained Rust adapters."""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
SOURCE = ROOT / "rust/oracle-native/triton-pinned"
RELEASE = ROOT / "rust/oracle-native/triton-507-build/src/libtriton/Release"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
RUNS = 10
sys.path.insert(0, str(HERE))
from adapter.operand_ast import INVALID, scenario


def load(name, path):
    """Load a helper under a distinct name so historical fixture modules keep their own imports."""
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


MODEL = load("operand_fixture_model", HERE / "corpus.py")


def digest(path):
    """Return SHA-256 over actual bytes, preserving historical line endings."""
    return sha256(path.read_bytes()).hexdigest()


def compact(value):
    """Serialize JSON deterministically while preserving observation-array order."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def read(path):
    """Decode a JSON evidence file, allowing historical UTF-8 BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def freeze(name, value, lines=False):
    """Create immutable evidence once and reject any later difference."""
    data = "".join(compact(row) + "\n" for row in value) if lines else json.dumps(value, indent=2) + "\n"
    path = HERE / name
    if path.exists():
        assert path.read_bytes() == data.encode("utf-8"), f"Frozen evidence differs: {path}"
    else:
        path.write_text(data, encoding="utf-8", newline="\n")


def run(*args, log=None):
    """Run a checked child process with an isolated log, returning decoded stdout."""
    result = subprocess.run(list(map(str, args)), cwd=ROOT, capture_output=True,
                            encoding="utf-8", errors="replace", timeout=1200)
    if log:
        path = HERE / "native-build/logs" / f"{log}.log"
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(result.stdout + result.stderr, encoding="utf-8", newline="\n")
    if result.returncode:
        raise RuntimeError(f"{args}: {result.returncode}\n{(result.stdout + result.stderr)[-6000:]}")
    return result.stdout


def preserve():
    """Check all preexisting artifacts, archived documentation and the unchanged source pin."""
    assert sys.version_info[:2] == (3, 14), "Use the retained isolated Python 3.14 runtime."
    baseline = read(HERE / "baseline.json")
    for name, expected in baseline["files"].items():
        path = HERE / "before" / name if name in baseline["docs"] else ROOT / name
        assert digest(path) == expected, f"Preexisting file changed: {name}"
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    lock = read(ROOT / "rust/source-lock.json")
    for name, expected in lock.items():
        assert digest(SOURCE / name) == expected, name
    native = read(ROOT / "rust/context-lea-planning/source-inventory.json")
    assert digest(RELEASE / "triton.dll") == native["native_dll_sha256"]
    assert digest(ROOT / "rust/oracle-native/triton.pyd") == native["native_dll_sha256"]
    assert digest(HERE / "native-build/Release/triton.dll") == native["native_dll_sha256"]
    assert digest(HERE / "native-build/Release/capstone.dll") == native["capstone_dll_sha256"]
    sibling = ROOT.parent / "Triton"
    assert run("git", "-C", sibling, "rev-parse", "HEAD").strip().startswith("3f8f04dc")
    assert not run("git", "-C", sibling, "status", "--porcelain=v1", "-uno")
    return {"prior_files_preserved": len(baseline["files"]) - len(baseline["docs"]),
            "documentation_before_images": len(baseline["docs"]), "source_lock_entries": len(lock)}


def semantic_projection(rows):
    """Validate printer triplets and return independently checkable state, value and error rows."""
    projected = []
    offset = 0
    while offset < len(rows):
        row = rows[offset]
        assert row[0] != "print", "Printer output must follow a successful node observation"
        projected.append(row)
        if row[0] in ("node", "second", "retained") and len(row) == 4:
            for rep in range(3):
                offset += 1
                printed = rows[offset]
                assert printed[:2] == ["print", rep] and isinstance(printed[2], str) and printed[2]
        offset += 1
    return projected


def transport_cases():
    """Return alternate valid encodings for escaped keys, negative zero and duplicate-key rules."""
    obj = dict(arch="arm32", family="shift", a=0, b=0, c=0)
    text = compact(obj)
    return [(text.replace('"a":0', '"a":-0'), obj),
            (text.replace('"arch"', '"\\u0061rch"'), obj),
            ('{"a":999,' + text[1:], obj),
            (' \t' + json.dumps(obj, indent=2) + '\n', obj)]


def native_cases():
    """Check every native scenario ten times, freezing full printer output before any port exists."""
    preserve()
    inputs, observations = [], []
    families = Counter()
    semantic_rows = printer_rows = 0
    errors = Counter()
    for req in MODEL.workloads():
        request = compact(req)
        want = MODEL.expected(req)
        first = None
        for _ in range(RUNS):
            actual = scenario(request)
            assert semantic_projection(json.loads(actual)) == want, (req, json.loads(actual), want)
            if first is None:
                first = actual
            assert actual == first, ("Nondeterministic native output", req)
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append(case | {"ok": first})
        families[req["family"]] += 1
        semantic_rows += len(want)
        printer_rows += sum(row[0] == "print" for row in json.loads(first))
        errors.update(row[1] for row in want if row[0] in ("node", "second", "setup") and len(row) in (2, 3))
    valid = transport_cases()
    invalid = MODEL.invalid_requests()
    for request, req in valid:
        first = scenario(request)
        assert semantic_projection(json.loads(first)) == MODEL.expected(req)
        assert all(scenario(request) == first for _ in range(RUNS - 1))
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append(case | {"ok": first})
    for request in invalid:
        assert all(scenario(request) == INVALID for _ in range(RUNS))
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append(case | {"ok": INVALID})
    assert len(inputs) == len({row["args"][0] for row in inputs})
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    sources = ["engines/symbolic/symbolicEngine.cpp", "includes/triton/symbolicEngine.hpp",
               "context/context.cpp", "callbacks/callbacks.cpp", "arch/arm/armOperandProperties.cpp",
               "arch/arm/arm32/arm32Cpu.cpp", "arch/arm/aarch64/aarch64Cpu.cpp",
               "includes/triton/archEnums.hpp", "ast/ast.cpp", "ast/astContext.cpp"]
    inventory = {"commit": PIN, "source_checkout": "rust/oracle-native/triton-pinned",
                 "native_dll_sha256": digest(RELEASE / "triton.dll"),
                 "capstone_dll_sha256": digest(RELEASE / "capstone.dll"),
                 "observer_dll_sha256": digest(HERE / "native-build/Release/operand_ast_oracle.dll"),
                 "python_version": sys.version.split()[0],
                 "sources": {"src/libtriton/" + name: digest(SOURCE / "src/libtriton" / name) for name in sources}}
    freeze("source-inventory.json", inventory)
    result = {"native_scenarios": sum(families.values()), "families": dict(families),
              "identical_runs_per_request": RUNS, "independent_semantic_rows_per_pass": semantic_rows,
              "exact_printer_rows_per_pass": printer_rows, "valid_transport_cases": len(valid),
              "invalid_requests": len(invalid), "recordable_cases": len(inputs),
              "reachable_error_messages": dict(sorted(errors.items()))}
    freeze("native-results.json", result)
    print(json.dumps(result, indent=2))


def legacy():
    """Reuse historical replay/relocation code while enforcing this checkpoint's current baseline."""
    module = load("retained_lea_planner", ROOT / "rust/context-lea-planning/verify.py")
    module.preserve = preserve
    module.HERE = HERE
    return module


def supplemental():
    """Freeze extra witnesses separately so initial observations remain byte-for-byte intact."""
    inputs, observations = [], []
    families = Counter()
    count = printer_rows = 0
    requests = list(MODEL.supplemental_workloads())
    for req in requests:
        request, wanted = compact(req), MODEL.supplemental_expected(req)
        actual = scenario(request)
        assert semantic_projection(json.loads(actual)) == wanted, (req, json.loads(actual), wanted)
        assert all(scenario(request) == actual for _ in range(RUNS - 1)), req
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append(case | {"ok": actual})
        families[req["family"]] += 1
        count += len(wanted)
        printer_rows += sum(row[0] == "print" for row in json.loads(actual))
    for family, shape in zip(("decoded-witness", "callback-witness", "mode-witness"), ((3, 1, 1), (2, 3, 2), (3, 8, 2))):
        for key, limit in zip(("a", "b", "c"), shape):
            for bad in (-1, limit, None, False, 0.0):
                obj = dict(arch="aarch64", family=family, a=0, b=0, c=0) | {key: bad}
                request = compact(obj)
                assert all(scenario(request) == INVALID for _ in range(RUNS))
                case = {"fn": "scenario", "args": [request]}
                inputs.append(case)
                observations.append(case | {"ok": INVALID})
    freeze("supplemental-inputs.jsonl", inputs, lines=True)
    freeze("supplemental-observations.jsonl", observations, lines=True)
    freeze("supplemental-results.json", {"native_scenarios": len(requests), "families": dict(families),
                                       "invalid_requests": len(inputs) - len(requests),
                                       "recordable_cases": len(inputs), "identical_runs_per_request": RUNS,
                                       "independent_semantic_rows_per_pass": count,
                                       "exact_printer_rows_per_pass": printer_rows,
                                       "observer_dll_sha256": digest(HERE / "native-build/Release/operand_ast_witness_oracle.dll")})
    original = [json.loads(line) for line in (HERE / "inputs.jsonl").read_text(encoding="utf-8").split("\n") if line]
    freeze("combined-inputs.jsonl", original + inputs, lines=True)
    print(f"Supplemental: {len(requests)} native witnesses, {len(inputs) - len(requests)} invalid requests", flush=True)


def retained():
    """Freshly replay all thirty unchanged adapters in native code and the built Rust modules."""
    helper = legacy()
    units = sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json"))
    assert len(units) == 30

    def replay(unit):
        name = unit.name.removesuffix("-unit").replace("-", "_")
        native = json.loads(run(sys.executable, __file__, "--replay", name, log="retained-" + name))
        rust = helper.rust_replay(unit)
        assert rust == native["native"]
        print(f"Retained {name}: {rust}/{rust} native and Rust", flush=True)
        return name, native | {"rust": rust}

    with ThreadPoolExecutor(max_workers=3) as pool:
        results = dict(pool.map(replay, units))
    assert sum(row["rust"] for row in results.values()) == 34048
    mapped = helper.port_map(units)
    assert mapped == 30
    freeze("retained-results.json", {"adapters": len(results), "native_cases": 34048,
                                    "rust_cases": 34048, "mapped_ports": mapped,
                                    "replays": dict(sorted(results.items()))})


def workspace():
    """Verify the unchanged production workspace with locked, offline dependencies."""
    commands = {"fmt": ["fmt", "--all", "--", "--check"],
                "check": ["check", "--workspace", "--all-targets", "--locked", "--offline"],
                "clippy": ["clippy", "--workspace", "--all-targets", "--locked", "--offline", "--", "-D", "warnings"],
                "test": ["test", "--workspace", "--locked", "--offline"],
                "release": ["build", "--workspace", "--release", "--locked", "--offline"]}
    results = {}
    for name, args in commands.items():
        output = run("cargo", *args, log="workspace-" + name)
        results[name] = {"passed": True}
        if name == "test":
            results[name]["tests_passed"] = sum(map(int, re.findall(r"test result: ok\. (\d+) passed", output)))
            assert results[name]["tests_passed"] == 604
        print(f"Workspace {name} passed", flush=True)
    run("cargo", "build", "--workspace", "--locked", "--offline", log="workspace-debug")
    freeze("workspace-results.json", results)


def report():
    """Assemble measured planning evidence, explicitly leaving implementation and gate pending."""
    preserved = preserve()
    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json", log="analyze"))
    assert analysis["start_here"] == ["operand_ast.py"]
    assert analysis["summary"]["ready"] == 1 and not analysis["summary"]["blocked"] and not analysis["summary"]["keep"]
    assert not analysis["dependencies"]
    freeze("analysis.json", analysis)
    mapped = read(HERE / "port-map.json")
    assert len(mapped["ports"]) == 30 and not mapped["not_ported"]
    assert not any(port.get("changed_upstream") for port in mapped["ports"])
    mirror = HERE / "native-build/relocated-reference"
    run("rust-anything", "map", mirror, "--crates", HERE / "native-build/relocated-crates", "--check", "--write", log="map-write")
    map_bytes = (mirror / "rust/PORT_MAP.md").read_bytes()
    map_output = HERE / "PORT_MAP.md"
    if map_output.exists():
        assert map_output.read_bytes() == map_bytes
    else:
        map_output.write_bytes(map_bytes)
    inventory = read(HERE / "source-inventory.json")
    assert digest(HERE / "native-build/Release/operand_ast_oracle.dll") == inventory["observer_dll_sha256"]
    supplement = read(HERE / "supplemental-results.json")
    assert digest(HERE / "native-build/Release/operand_ast_witness_oracle.dll") == supplement["observer_dll_sha256"]
    for name, wanted in inventory["sources"].items():
        assert digest(SOURCE / name) == wanted
    result = {"passed": True, "checkpoint": "ADR-056 decorated ARM operand AST native planning",
              **read(HERE / "native-results.json"), **preserved,
              "supplemental": read(HERE / "supplemental-results.json"),
              "retained": read(HERE / "retained-results.json"),
              "workspace": read(HERE / "workspace-results.json"),
              "production_rust_changed": False, "bridge_generated": False,
              "new_diff_gate_bench": "pending implementation approval"}
    original = read(HERE / "native-results.json")
    result["totals"] = {key: original[key] + supplement[key] for key in
                        ("native_scenarios", "recordable_cases", "invalid_requests",
                         "independent_semantic_rows_per_pass", "exact_printer_rows_per_pass")}
    result["totals"]["valid_transport_cases"] = original["valid_transport_cases"]
    result["plan_sha256"] = digest(ROOT / "rust/operand-ast-plan.md")
    result["research_sha256"] = digest(ROOT / "rust/research/operand-ast-contracts.md")
    artifacts = sorted(path for path in HERE.rglob("*") if path.is_file()
                       and not {"native-build", "__pycache__", "before"}.intersection(path.parts)
                       and path.name != "validation.json")
    result["artifacts_sha256"] = {path.relative_to(HERE).as_posix(): digest(path) for path in artifacts}
    freeze("validation.json", result)
    print(json.dumps({key: value for key, value in result.items() if key not in ("artifacts_sha256", "retained")}, indent=2))


def main():
    """Run one verification part or the complete native planning checkpoint."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("native", "supplemental", "workspace", "retained", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    if args.replay:
        print(json.dumps(legacy().native_replay(args.replay)))
        return
    preserve()
    for name, action in (("native", native_cases), ("supplemental", supplemental), ("workspace", workspace), ("retained", retained), ("report", report)):
        if args.part in (None, name):
            action()


if __name__ == "__main__":
    main()
