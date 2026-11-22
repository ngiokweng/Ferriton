"""Reproduce the native adapter/coverage checkpoint, before Rust graph code.

python rust/ast-foundation-planning/verify.py
Build native/ first as described in README.md. No retained recording is modified.
"""
from collections import Counter
import ctypes
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
TOOL = REPO.parent / "rust-anything/target/debug/rust-anything.exe"
sys.path.insert(0, str(REPO / "rust/reference"))
from ast_foundation import scenario
from corpus import workloads
from original_tests import collect


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(name, data):
    (HERE / name).write_text(json.dumps(data, indent=2, ensure_ascii=False)+"\n", encoding="utf-8")


def run(args, **kwargs):
    return subprocess.run(list(map(str, args)), cwd=REPO, capture_output=True, text=True,
                          encoding="utf-8", errors="strict", timeout=60, **kwargs)


def audit():
    assert run(["git", "-C", ORIGINAL, "rev-parse", "HEAD"]).stdout.strip() == PIN
    status = run(["git", "-C", ORIGINAL, "status", "--porcelain"])
    assert status.returncode == 0 and not status.stdout.strip()
    source_lock = json.loads((REPO / "rust/source-lock.json").read_text())
    for name, expected in source_lock.items():
        assert digest(ORIGINAL / name) == expected, name
    baseline = json.loads((HERE / "baseline.json").read_text())["sha256"]
    for name, expected in baseline.items():
        assert digest(REPO / name) == expected, name
    build = HERE / "native-build/Release"
    expected_dll = "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
    assert digest(build / "triton.dll") == digest(REPO / "rust/oracle-native/triton.pyd") == expected_dll
    import _ast_foundation_oracle as native
    sources = {}
    for row in native.source_fingerprints.strip("|").split("|"):
        name, expected = row.split("=")
        path = ORIGINAL / "src/libtriton" / name
        assert digest(path) == expected, name
        sources[name] = {"sha256": expected, "lines": len(path.read_text(encoding="utf-8").splitlines())}
    save("source-inventory.json", {"commit": PIN, "files": sources})
    return {"original_commit": PIN, "original_worktree_clean": True,
            "prior_source_hashes_matched": len(source_lock), "unchanged_artifacts": len(baseline),
            "native_sources_matched": len(sources), "native_dll_sha256": expected_dll,
            "oracle_module_sha256": digest(build / "_ast_foundation_oracle.pyd")}


def errors_in(value):
    if isinstance(value, dict):
        if "error" in value:
            yield value["error"]
        for v in value.values():
            yield from errors_in(v)
    elif isinstance(value, list):
        for v in value:
            yield from errors_in(v)


def source_errors(observed):
    # Error inventory for the exact supported functions, not the entire AST file.
    selections = {
        "ast/ast.cpp": ["AbstractNode::setChild", "BvaddNode::init", "BvxorNode::init", "BvNode::init"],
        "ast/astContext.cpp": ["AstContext::variable", "AstContext::initVariable", "AstContext::updateVariable", "AstContext::getVariableNode", "AstContext::getVariableValue"],
        "engines/symbolic/symbolicExpression.cpp": ["SymbolicExpression::getAst", "SymbolicExpression::getNewAst", "SymbolicExpression::getFormattedId", "SymbolicExpression::getFormattedComment", "SymbolicExpression::getFormattedExpression"],
        "ast/representations/astRepresentation.cpp": ["AstRepresentation::setMode"],
        "arch/memoryAccess.cpp": ["MemoryAccess::MemoryAccess"],
        "arch/bitsVector.cpp": ["BitsVector::setHigh", "BitsVector::setLow", "BitsVector::setBits"],
    }
    inventory = []
    for filename, functions in selections.items():
        for index, line in enumerate((ORIGINAL / "src/libtriton" / filename).read_text(encoding="utf-8").splitlines(), 1):
            match = re.search(r'throw .*?\("([^"]+)"\)', line)
            if not match or not any(match[1].startswith(f+"()") for f in functions):
                continue
            message = match[1]
            if "Not enough memory" in message:
                disposition = "allocator-failure outside the normally allocated domain"
            elif "array as argument" in message:
                disposition = "requires ARRAY input; outside the six-kind domain"
            elif "Invalid AST representation mode" in message:
                disposition = "unreachable via validated public setRepresentationMode"
            else:
                assert observed[message] > 0, (filename, index, message)
                disposition = "observed"
            inventory.append({"source": f"src/libtriton/{filename}:{index}", "message": message,
                              "disposition": disposition, "observations": observed[message]})
    return inventory


def characterize():
    original = collect()
    save("original-tests.json", original["report"])
    cases = list(workloads()) + [dict(row, area="original-tests") for row in original["inputs"]]
    assert len({c["name"] for c in cases}) == len(cases)
    errors, areas, actions = Counter(), Counter(), Counter()
    recorded = []
    with (HERE / "inputs.jsonl").open("w", encoding="utf-8") as inputs:
        for case in cases:
            request = json.dumps(case["request"], ensure_ascii=False, separators=(",", ":"))
            first, second = scenario(request), scenario(request)
            assert first == second, (case["name"], "native runs disagree; do not normalize")
            assert first != '"invalid request"', case["name"]
            value = json.loads(first)
            assert len(value) == len(case["request"]["ops"]), case["name"]
            errors.update(errors_in(value))
            areas[case["area"]] += 1
            actions.update(op["op"] for op in case["request"]["ops"])
            inputs.write(json.dumps({"fn": "scenario", "args": [request]}, ensure_ascii=False)+"\n")
            recorded.append({"name": case["name"], "area": case["area"], "request": case["request"], "result": value})
    with (HERE / "observations.jsonl").open("w", encoding="utf-8") as output:
        for row in recorded:
            output.write(json.dumps(row, ensure_ascii=False, separators=(",", ":"))+"\n")
    invalid = ["", "null", "[]", "{}", '{"ops":[null]}', '{"ops":[{"op":"unknown"}]}',
               '{"ops":[{"op":"node_state","node":"missing"}]}']
    assert all(scenario(s) == '"invalid request"' for s in invalid)
    coverage = {"scenarios": len(cases), "runs_per_scenario": 2, "identical": True,
                "operations_per_run": sum(actions.values()), "areas": dict(areas), "actions": dict(sorted(actions.items())),
                "distinct_native_errors": len(errors), "native_error_observations": sum(errors.values()),
                "errors": dict(sorted(errors.items())), "source_error_inventory": source_errors(errors),
                "invalid_transport_examples": len(invalid), "noise_normalization": "none",
                "recording_status": "native planning observations plus rust-anything-compatible inputs; no Rust unit/cases.jsonl yet"}
    save("coverage.json", coverage)
    return coverage


def depth_probes():
    if os.name == "nt":
        # Children inherit this, preventing Windows crash dialogs for isolated probes.
        ctypes.windll.kernel32.SetErrorMode(0x0001 | 0x0002)
    specs = []
    for shape in ("add", "reference"):
        for level in (9999, 10000, 10001, 19999, 20000, 20001):
            for action in ("drop", "interior", "no-garbage"):
                specs.append(("ast_depth", level, shape, action))
        for level in (10001, 20001):
            for action in ("duplicate", "unroll", "print"):
                specs.append(("ast_depth", level, shape, action))
        for level in (512, 10001):
            for action in ("drop", "unroll", "print"):
                specs.append(("ast_depth_small", level, shape, action))
    results = []
    for index, (exe, level, shape, action) in enumerate(specs):
        command = [HERE / "native-build/Release" / (exe+".exe"), level, shape, action]
        first, second = run(command), run(command)
        assert (first.returncode, first.stdout, first.stderr) == (second.returncode, second.stdout, second.stderr), command
        if exe == "ast_depth":
            assert first.returncode == 0, (command, first.stderr)
            lines = dict(line.split("=", 1) for line in first.stdout.splitlines())
            assert int(lines["root"].split(",")[0]) == level
            if action == "no-garbage":
                assert lines["context_without_garbage"] == ("1" if level >= 10000 else "0")
            else:
                assert lines["leaf_after_release"] == lines["context_alive"] == "0", command
        elif first.returncode:
            assert first.returncode & 0xffffffff == 0xc00000fd, (command, first.returncode, first.stderr)
        results.append({"exe": exe, "level": level, "shape": shape, "action": action,
                        "stack_reserve_bytes": 67108864 if exe == "ast_depth" else 262144,
                        "runs": 2, "identical": True, "exit_code": first.returncode,
                        "status": "success" if not first.returncode else "native stack overflow; outside safe Rust behavior contract",
                        "stdout": first.stdout, "stderr": first.stderr})
        if index % 6 == 0:
            print(f"depth probes: {index+1}/{len(specs)}", flush=True)
    build = HERE / "native-build/Release"
    report = {"probes": len(results), "runs_per_probe": 2,
              "large_stack_successes": sum(r["exe"] == "ast_depth" and r["exit_code"] == 0 for r in results),
              "small_stack_successes": sum(r["exe"] == "ast_depth_small" and r["exit_code"] == 0 for r in results),
              "small_stack_overflows": sum(r["exe"] == "ast_depth_small" and r["exit_code"] != 0 for r in results),
              "executables": {exe: digest(build / (exe+".exe")) for exe in ("ast_depth", "ast_depth_small")},
              "results": results, "scope": "Native characterization only. Small-stack failures are exposed, never normalized into a Rust expectation. Deep print observes byte lengths/FNV1a digests, ordinary scenarios keep complete exact text."}
    save("depth-observations.json", report)
    return report


def retained_lifetime_tests():
    build = REPO / "rust/ast-planning/native-build"
    source = ORIGINAL / "src/testers/unittests/test_ast_lifetime.cpp"
    generated = build / "test_ast_lifetime_arm.cpp"
    original = source.read_text(encoding="utf-8")
    assert original.count("ARCH_X86_64") == 6
    assert generated.read_text(encoding="utf-8") == original.replace("ARCH_X86_64", "ARCH_AARCH64")
    command = [build / "Release/ast_lifetime.exe"]
    previous = json.loads((REPO / "rust/ast-planning/native-observations.json").read_text())
    assert digest(command[0]) == previous["outputs"]["ast_lifetime"]["exe_sha256"]
    assert digest(build / "Release/triton.dll") == previous["native_dll_sha256"]
    first, second = run(command), run(command)
    assert first.returncode == second.returncode == 0
    assert first.stdout == second.stdout and "6/6 tests passed" in first.stdout
    report = {"tests": 6, "runs": 2, "stdout": first.stdout, "source_sha256": digest(source),
              "generated_source_sha256": digest(generated), "fixture_replacements": 6,
              "executable_sha256": digest(command[0])}
    save("native-lifetime-tests.json", report)
    return report


def main():
    before = audit()
    coverage = characterize()
    print(f"native scenarios: {coverage['scenarios']} twice, exact", flush=True)
    depth = depth_probes()
    lifetime = retained_lifetime_tests()
    analysis = run([TOOL, "analyze", REPO / "rust/reference", "--lang", "python", "--json"])
    assert analysis.returncode == 0, analysis.stderr
    save("analysis.json", json.loads(analysis.stdout))
    mapped = run([TOOL, "map", REPO / "rust/reference", "--crates", REPO / "rust", "--check", "--write", "--json"])
    assert mapped.returncode == 0, mapped.stderr
    port_map = json.loads(mapped.stdout)
    save("port-map.json", port_map)
    assert len(port_map["ports"]) == 8 and not any(p.get("changed_upstream") for p in port_map["ports"])
    assert len(port_map["not_ported"]) == 1 and port_map["not_ported"][0]["unit"] == "ast_foundation.py"
    (REPO / "rust/PORT_MAP.md").write_bytes((REPO / "rust/reference/rust/PORT_MAP.md").read_bytes())
    assert before == audit()
    artifacts = {p.relative_to(REPO).as_posix(): digest(p) for p in sorted(HERE.rglob("*"))
                 if p.is_file() and "native-build" not in p.parts and "__pycache__" not in p.parts and p.name != "validation.json"}
    for name in ("rust/reference/ast_foundation.py", "rust/ast-foundation-plan.md", "rust/research/ast-foundation-coverage.md"):
        artifacts[name] = digest(REPO / name)
    report = {"passed": True, "checkpoint": "ADR-015", "kind": "native AST/reference adapter and coverage plan; no Rust graph implementation",
              "audit": before, "scenarios": coverage["scenarios"], "operations_per_run": coverage["operations_per_run"],
              "distinct_native_errors": coverage["distinct_native_errors"], "widths": 512,
              "deep_native_probes": depth["probes"], "deep_large_stack_successes": depth["large_stack_successes"],
              "small_stack_overflows": depth["small_stack_overflows"], "native_lifetime_tests": lifetime["tests"],
              "original_test_methods_captured": 6, "prior_ports": 8, "changed_upstream": 0,
              "next_adapter_without_port": "ast_foundation.py", "new_gate_diff_bench": "not applicable before approved Rust graph implementation",
              "historical_gates": "ADR-014 results retained, not represented as newly executed",
              "tool_sha256": digest(TOOL), "artifacts_sha256": artifacts}
    save("validation.json", report)
    print(json.dumps({k: v for k, v in report.items() if k != "artifacts_sha256"}, indent=2))


if __name__ == "__main__":
    main()
