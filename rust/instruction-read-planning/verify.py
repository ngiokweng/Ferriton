"""Verify native planning evidence while preserving production and every prior checkpoint."""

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
sys.path.insert(0, str(HERE))
from adapter.instruction_read import INVALID, scenario
import corpus


def digest(path):
    """Hash an artifact's exact bytes, including recorded line endings."""
    return sha256(path.read_bytes()).hexdigest()


def read(path):
    """Decode JSON evidence, accepting retained Windows BOMs."""
    return json.loads(path.read_text(encoding="utf-8-sig"))


def compact(value):
    """Serialize stable JSON without changing observation-array ordering."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def freeze(name, value, lines=False):
    """Create evidence once; reject later changes instead of replacing expected results."""
    text = "".join(compact(row) + "\n" for row in value) if lines else json.dumps(value, indent=2) + "\n"
    path = HERE / name
    if path.exists():
        assert path.read_bytes() == text.encode("utf-8"), f"Frozen evidence changed: {path}"
    else:
        path.write_text(text, encoding="utf-8", newline="\n")


def run(*args, log=None):
    """Run a checked subprocess, preserving diagnostic output only under this checkpoint."""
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
    """Check production, dirty work, old evidence, archived docs and native source/binary pins."""
    assert sys.version_info[:2] == (3, 14), "Use the retained isolated Python 3.14 runtime."
    baseline = read(HERE / "baseline.json")
    for name, wanted in baseline["files"].items():
        path = HERE / "before" / name if name in baseline["docs"] else ROOT / name
        assert digest(path) == wanted, f"Prior artifact changed: {name}"
    assert run("git", "-C", SOURCE, "rev-parse", "HEAD").strip() == PIN
    assert not run("git", "-C", SOURCE, "status", "--porcelain=v1", "-uno")
    native = read(ROOT / "rust/operand-ast-planning/source-inventory.json")
    lock = read(ROOT / "rust/source-lock.json")
    for name, wanted in (lock | native["sources"]).items():
        assert digest(SOURCE / name) == wanted, name
    for path in (RELEASE / "triton.dll", ROOT / "rust/oracle-native/triton.pyd",
                 HERE / "native-build/Release/triton.dll"):
        assert digest(path) == native["native_dll_sha256"]
    assert digest(HERE / "native-build/Release/capstone.dll") == native["capstone_dll_sha256"]
    # An observer is source-pinned at its first successful native/model run.
    if (HERE / "source-inventory.json").exists():
        inventory = read(HERE / "source-inventory.json")
        assert digest(HERE / "native-build/Release/instruction_read_oracle.dll") == inventory["observer_dll_sha256"]
        for name, wanted in inventory["sources"].items():
            assert digest(SOURCE / name) == wanted, name
        for name, wanted in inventory["fixture_sources"].items():
            assert digest(HERE / name) == wanted, name
    if (HERE / "supplemental-results.json").exists():
        extra = read(HERE / "supplemental-results.json")
        assert digest(HERE / "native-build/supplement/Release/instruction_read_supplement.dll") == extra["observer_dll_sha256"]
        for name, wanted in extra["fixture_sources"].items():
            assert digest(HERE / name) == wanted, name
        for name in ("triton.dll", "capstone.dll"):
            expected = native["native_dll_sha256" if name == "triton.dll" else "capstone_dll_sha256"]
            assert digest(HERE / "native-build/supplement/Release" / name) == expected, name
    return {"prior_files_preserved": len(baseline["files"]) - len(baseline["docs"]),
            "documentation_before_images": len(baseline["docs"]), "source_lock_entries": len(lock)}


def projection(rows):
    """Validate complete printer triplets and return independently checkable semantic rows."""
    semantic = []
    offset = 0
    while offset < len(rows):
        row = rows[offset]
        assert row[0] not in ("print", "fixture-error"), row
        semantic.append(row)
        if row[0] in ("result", "first", "second", "retained-first", "retained-second", "published-load") and len(row) == 4:
            for rep in range(3):
                offset += 1
                printed = rows[offset]
                assert printed[:3] == ["print", row[0], rep] and isinstance(printed[3], str) and printed[3]
        offset += 1
    return semantic


def native():
    """Repeat all native requests and compare semantic rows against the independent model."""
    preserve()
    inputs, observations = [], []
    families, errors = Counter(), Counter()
    semantic_rows = printer_rows = 0
    for req in corpus.workloads():
        request = compact(req)
        want = corpus.expected(req)
        first = None
        for _ in range(RUNS):
            actual = scenario(request)
            assert projection(json.loads(actual)) == want, (req, json.loads(actual), want)
            if first is None:
                first = actual
            assert actual == first, ("Nondeterministic native output", req)
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append(case | {"ok": first})
        families[req["family"]] += 1
        semantic_rows += len(want)
        printer_rows += sum(row[0] == "print" for row in json.loads(first))
        errors.update(row[1] for row in want if row[0] == "result" and len(row) == 2)
    request = compact(dict(arch="arm32", family="scalar", a=0, b=0, c=0))
    valid = [request.replace('"a":0', '"a":-0'), request.replace('"arch"', '"\\u0061rch"'),
             '{"a":999,' + request[1:], " \t" + json.dumps(json.loads(request), indent=2) + "\n"]
    for text in valid:
        wanted = scenario(request)
        assert all(scenario(text) == wanted for _ in range(RUNS))
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": wanted})
    invalid = corpus.invalid_requests()
    for text in invalid:
        assert all(scenario(text) == INVALID for _ in range(RUNS)), text
        case = {"fn": "scenario", "args": [text]}
        inputs.append(case)
        observations.append(case | {"ok": INVALID})
    freeze("inputs.jsonl", inputs, lines=True)
    freeze("observations.jsonl", observations, lines=True)
    inventory = read(ROOT / "rust/operand-ast-planning/source-inventory.json")
    inventory["observer_dll_sha256"] = digest(HERE / "native-build/Release/instruction_read_oracle.dll")
    paths = ["src/libtriton/arch/instruction.cpp", "src/libtriton/arch/operandWrapper.cpp",
             "src/libtriton/arch/register.cpp", "src/libtriton/arch/immediate.cpp",
             "src/libtriton/arch/memoryAccess.cpp", "src/libtriton/arch/architecture.cpp",
             "src/libtriton/includes/triton/instruction.hpp", "src/libtriton/includes/triton/operandWrapper.hpp",
             "src/libtriton/includes/triton/arm32.spec", "src/libtriton/includes/triton/aarch64.spec"]
    inventory["sources"].update({name: digest(SOURCE / name) for name in paths})
    inventory["fixture_sources"] = {name: digest(HERE / name) for name in
                                     ("native/observe.cpp", "native/CMakeLists.txt", "adapter/instruction_read.py", "corpus.py")}
    freeze("source-inventory.json", inventory)
    analysis = json.loads(run("rust-anything", "analyze", HERE / "adapter", "--lang", "python", "--json", log="analyze"))
    assert analysis["start_here"] == ["instruction_read.py"] and analysis["summary"]["blocked"] == analysis["summary"]["keep"] == 0
    freeze("analysis.json", analysis)
    result = {"native_scenarios": sum(families.values()), "families": dict(families),
              "identical_runs_per_request": RUNS, "independent_semantic_rows_per_pass": semantic_rows,
              "exact_printer_rows_per_pass": printer_rows, "valid_transport_cases": len(valid),
              "invalid_requests": len(invalid), "recordable_cases": len(inputs),
              "reachable_error_messages": dict(sorted(errors.items())),
              "effect_projection": "Native primary-key ordering is exact. Equal observations within duplicate keys remain indistinguishable; the identity family records handle equality and counts without pointer-dependent tie iteration, within ADR-029."}
    freeze("native-results.json", result)
    print(json.dumps(result, indent=2), flush=True)


def legacy():
    """Load verified replay/relocation logic with this checkpoint's preservation boundary."""
    path = ROOT / "rust/context-lea-planning/verify.py"
    spec = importlib.util.spec_from_file_location("instruction_read_retained", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    module.preserve = preserve
    module.HERE = HERE
    module.freeze = freeze
    return module


def supplemental():
    """Freeze extra witnesses separately and prove the combined facade preserves initial cases."""
    from candidate.instruction_read import scenario as combined_scenario
    import supplemental as model
    inputs, observations = [], []
    families = Counter()
    semantic_rows = printer_rows = 0
    for req in model.workloads():
        request = compact(req)
        want = model.expected(req)
        first = None
        for _ in range(RUNS):
            actual = combined_scenario(request)
            assert projection(json.loads(actual)) == want, (req, json.loads(actual), want)
            if first is None:
                first = actual
            assert actual == first, ("Nondeterministic supplemental output", req)
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append(case | {"ok": first})
        families[req["family"]] += 1
        semantic_rows += len(want)
        printer_rows += sum(row[0] == "print" for row in json.loads(first))
    invalid = list(model.invalid_requests())
    for request in invalid:
        assert all(combined_scenario(request) == INVALID for _ in range(RUNS))
        case = {"fn": "scenario", "args": [request]}
        inputs.append(case)
        observations.append(case | {"ok": INVALID})
    original = [json.loads(line) for line in (HERE / "observations.jsonl").read_text(encoding="utf-8").split("\n") if line]
    assert all(combined_scenario(*case["args"]) == case["ok"] for case in original)
    freeze("supplemental-inputs.jsonl", inputs, lines=True)
    freeze("supplemental-observations.jsonl", observations, lines=True)
    freeze("combined-inputs.jsonl", [{"fn": row["fn"], "args": row["args"]} for row in original] + inputs, lines=True)
    freeze("combined-observations.jsonl", original + observations, lines=True)
    analysis = json.loads(run("rust-anything", "analyze", HERE / "candidate", "--lang", "python", "--json", log="analyze-combined"))
    assert analysis["start_here"] == ["instruction_read.py"] and not analysis["dependencies"]
    freeze("analysis-combined.json", analysis)
    result = {"native_scenarios": sum(families.values()), "families": dict(families),
              "identical_runs_per_request": RUNS, "independent_semantic_rows_per_pass": semantic_rows,
              "exact_printer_rows_per_pass": printer_rows, "invalid_requests": len(invalid),
              "recordable_cases": len(inputs), "initial_cases_preserved_by_combined_facade": len(original),
              "observer_dll_sha256": digest(HERE / "native-build/supplement/Release/instruction_read_supplement.dll"),
              "fixture_sources": {name: digest(HERE / name) for name in
                                   ("native-supplement/observe.cpp", "native-supplement/CMakeLists.txt", "candidate/instruction_read.py", "supplemental.py")}}
    freeze("supplemental-results.json", result)
    print(json.dumps(result, indent=2), flush=True)


def replay(name):
    """Replay one unchanged adapter in both native and freshly built Rust code."""
    helper = legacy()
    result = helper.native_replay(name)
    unit = ROOT / "rust" / (name.replace("_", "-") + "-unit")
    count = helper.rust_replay(unit)
    assert result["native"] == count
    return result | {"rust": count}


def retained():
    """Rebuild once before loading DLLs, then replay all 38,965 retained cases."""
    run("cargo", "build", "--workspace", "--locked", "--offline", log="workspace-debug")
    units = sorted(path.parent for path in (ROOT / "rust").glob("*-unit/rust-anything.json"))
    assert len(units) == 31

    def one(unit):
        name = unit.name.removesuffix("-unit").replace("-", "_")
        result = json.loads(run(sys.executable, __file__, "--replay", name, log="retained-" + name))
        print(f"Retained {name}: native/Rust {result['rust']}/{result['rust']}", flush=True)
        return name, result

    with ThreadPoolExecutor(max_workers=3) as pool:
        results = dict(pool.map(one, units))
    count = sum(row["rust"] for row in results.values())
    assert count == 38965
    mapped = legacy().port_map(units)
    assert mapped == 31
    mirror = HERE / "native-build/relocated-reference"
    crates = HERE / "native-build/relocated-crates"
    run("rust-anything", "map", mirror, "--crates", crates, "--check", "--write", log="map-write")
    shutil.copyfile(mirror / "rust/PORT_MAP.md", HERE / "PORT_MAP.md")
    freeze("retained-results.json", {"adapters": len(results), "native_cases": count,
                                     "rust_cases": count, "mapped_ports": mapped, "replays": results})


def workspace():
    """Check the unchanged workspace using the locked offline toolchain."""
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
    freeze("workspace-results.json", results)


def report():
    """Assemble the planning checkpoint without claiming an unimplemented Rust gate."""
    native_result = read(HERE / "native-results.json")
    extra = read(HERE / "supplemental-results.json")
    retained_result = read(HERE / "retained-results.json")
    result = {"passed": True, "checkpoint": "ADR-058 instruction-aware ARM AST read planning",
              "native": native_result, "supplemental": extra, "retained": retained_result,
              "total_native_scenarios": native_result["native_scenarios"] + extra["native_scenarios"],
              "total_recordable_cases": native_result["recordable_cases"] + extra["recordable_cases"],
              "independent_semantic_rows_per_pass": native_result["independent_semantic_rows_per_pass"] + extra["independent_semantic_rows_per_pass"],
              "exact_printer_rows_per_pass": native_result["exact_printer_rows_per_pass"] + extra["exact_printer_rows_per_pass"],
              "workspace": read(HERE / "workspace-results.json"), "preservation": preserve(),
              "implementation_started": False, "new_bridge_generated": False,
              "new_gate_or_benchmark_claimed": False,
              "plan": "rust/instruction-read-plan.md", "research": "rust/research/instruction-read-contracts.md"}
    result["checkpoint_sources_sha256"] = {name: digest(HERE / name) for name in
                                           ("verify.py", "build.py", "build_supplement.py", "native/observe.cpp", "native/CMakeLists.txt", "adapter/instruction_read.py", "corpus.py",
                                            "native-supplement/observe.cpp", "native-supplement/CMakeLists.txt", "candidate/instruction_read.py", "supplemental.py")}
    result["documentation_sha256"] = {name: digest(ROOT / name) for name in
                                      ("rust/instruction-read-plan.md", "rust/research/instruction-read-contracts.md", "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md")}
    freeze("validation.json", result)
    print(json.dumps({"passed": True, "native_cases": result["total_recordable_cases"],
                      "retained_cases": retained_result["rust_cases"], "preservation": result["preservation"]}), flush=True)


def main():
    """Run parts in separate processes to keep loaded Windows DLLs clear of later builds."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("part", nargs="?", choices=("native", "supplemental", "workspace", "retained", "report"))
    parser.add_argument("--replay")
    args = parser.parse_args()
    preserve()
    if args.replay:
        print(json.dumps(replay(args.replay)))
    elif args.part:
        {"native": native, "supplemental": supplemental, "workspace": workspace, "retained": retained, "report": report}[args.part]()
    else:
        for part in ("native", "supplemental", "workspace", "retained", "report"):
            print(run(sys.executable, __file__, part, log="part-" + part), flush=True)


if __name__ == "__main__":
    main()
