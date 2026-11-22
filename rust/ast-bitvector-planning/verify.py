"""Reproduce the bounded native evidence without editing retained recordings."""
from collections import Counter
import hashlib
import json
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
from ast_bitvector import scenario
from corpus import BINARY, KINDS, workloads
from generate_native import generated_source
from original_tests import collect


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(name, value):
    (HERE / name).write_text(json.dumps(value, indent=2, ensure_ascii=False)+"\n", encoding="utf-8")


def run(args):
    result = subprocess.run(list(map(str, args)), cwd=REPO, capture_output=True,
                            text=True, encoding="utf-8", errors="strict", timeout=60)
    assert result.returncode == 0, (list(map(str, args)), result.stdout, result.stderr)
    return result.stdout


def audit():
    assert run(["git", "-C", ORIGINAL, "rev-parse", "HEAD"]).strip() == PIN
    assert not run(["git", "-C", ORIGINAL, "status", "--porcelain"]).strip()
    sources = json.loads((REPO / "rust/source-lock.json").read_text())
    for name, expected in sources.items():
        assert digest(ORIGINAL / name) == expected, name
    baseline = json.loads((HERE / "baseline.json").read_text())["sha256"]
    for name, expected in baseline.items():
        assert digest(REPO / name) == expected, name
    build = HERE / "native-build"
    assert (build / "bitvector.cpp").read_text(encoding="utf-8") == generated_source()
    expected_dll = "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
    assert digest(build / "Release/triton.dll") == digest(REPO / "rust/oracle-native/triton.pyd") == expected_dll
    import _ast_bitvector_oracle as native
    native_sources = {}
    for row in native.source_fingerprints.strip("|").split("|"):
        name, expected = row.split("=")
        path = ORIGINAL / "src/libtriton" / name
        assert digest(path) == expected, name
        native_sources[name] = expected
    save("source-inventory.json", {"commit": PIN, "sha256": native_sources})
    return {"original_commit": PIN, "original_worktree_clean": True,
            "prior_source_hashes_matched": len(sources), "retained_artifacts_matched": len(baseline),
            "native_source_hashes_matched": len(native_sources), "native_dll_sha256": expected_dll,
            "oracle_module_sha256": digest(build / "Release/_ast_bitvector_oracle.pyd"),
            "generated_transport_sha256": digest(build / "bitvector.cpp")}


def errors_in(value):
    if isinstance(value, dict):
        if "error" in value:
            yield value["error"]
        for child in value.values():
            yield from errors_in(child)
    elif isinstance(value, list):
        for child in value:
            yield from errors_in(child)


def source_errors(observed):
    functions = {"Bv"+kind+"Node::init" for kind in KINDS}
    functions.update("AstContext::bv"+kind for kind in KINDS)
    inventory = []
    for filename in ("ast/ast.cpp", "ast/astContext.cpp"):
        lines = (ORIGINAL / "src/libtriton" / filename).read_text(encoding="utf-8").splitlines()
        for index, line in enumerate(lines, 1):
            match = re.search(r'throw .*?\("([^"]+)"\)', line)
            if not match or not any(match[1].startswith(function+"()") for function in functions):
                continue
            message = match[1]
            if "Not enough memory" in message:
                disposition = "allocation failure excluded by normal-allocation domain"
            elif "array as argument" in message:
                disposition = "requires arrays, outside this bounded node family"
            elif message.startswith("BvorNode") and "same size" in message:
                assert "children[0]->getBitvectorSize() != this->children[0]->getBitvectorSize()" in lines[index-2]
                disposition = "unreachable self-comparison in pinned source; mixed widths observed"
            else:
                assert observed[message] > 0, (filename, index, message)
                disposition = "observed"
            inventory.append({"source": f"src/libtriton/{filename}:{index}", "message": message,
                              "disposition": disposition, "observations": observed[message]})
    assert sum(row["disposition"] == "observed" for row in inventory) == 31
    return inventory


def characterize():
    original = collect()
    save("original-tests.json", original["report"])
    cases = list(workloads()) + [dict(row, area="original-tests") for row in original["inputs"]]
    assert len({case["name"] for case in cases}) == len(cases)
    errors, areas, actions, operators = Counter(), Counter(), Counter(), Counter()
    with (HERE / "inputs.jsonl").open("w", encoding="utf-8") as inputs, (HERE / "observations.jsonl").open("w", encoding="utf-8") as observations:
        for index, case in enumerate(cases):
            request = json.dumps(case["request"], ensure_ascii=False, separators=(",", ":"))
            first, second = scenario(request), scenario(request)
            assert first == second, (case["name"], "native runs disagree; do not normalize")
            value = json.loads(first)
            assert isinstance(value, list) and len(value) == len(case["request"]["ops"]), (case["name"], value)
            native_errors = list(errors_in(value))
            assert not native_errors or case["area"] in ("modes-and-identity", "mutation-errors-extra-children-and-recovery"), (case["name"], native_errors)
            errors.update(native_errors)
            areas[case["area"]] += 1
            actions.update(op["op"] for op in case["request"]["ops"])
            operators.update(op["kind"] for op in case["request"]["ops"] if op["op"] == "node" and op["kind"] in KINDS)
            inputs.write(json.dumps({"fn": "scenario", "args": [request]}, ensure_ascii=False)+"\n")
            observations.write(json.dumps(dict(case, result=value), ensure_ascii=False, separators=(",", ":"))+"\n")
            if index % 400 == 0:
                print(f"native scenarios: {index+1}/{len(cases)} twice, exact", flush=True)
    invalid = ("", "null", "[]", "{}", '{"ops":[null]}', '{"ops":[{"op":"unknown"}]}',
               '{"ops":[{"op":"node_state","node":"missing"}]}')
    assert all(scenario(request) == '"invalid request"' for request in invalid)
    coverage = {"scenarios": len(cases), "runs_per_scenario": 2, "identical": True,
                "operations_per_run": sum(actions.values()), "areas": dict(areas),
                "actions": dict(sorted(actions.items())), "operator_constructions": dict(sorted(operators.items())),
                "new_node_kinds": len(KINDS), "widths_per_kind": 512, "representations_per_width": 3,
                "distinct_native_errors": len(errors), "native_error_observations": sum(errors.values()),
                "errors": dict(sorted(errors.items())), "source_error_inventory": source_errors(errors),
                "invalid_transport_examples": len(invalid), "noise_normalization": "none",
                "known_differences": "none", "float_tolerance": "none",
                "recording_status": "original-only observations and rust-anything-compatible inputs; no new Rust diff/gate"}
    save("coverage.json", coverage)
    return coverage


def retained_foundation():
    from ast_foundation import scenario as foundation
    count = 0
    for line in (REPO / "rust/ast-foundation-unit/cases.jsonl").read_text(encoding="utf-8").splitlines():
        case = json.loads(line)
        expected = case.get("ok")
        if expected is not None:
            assert scenario(*case["args"]) == foundation(*case["args"]) == expected, count
        else:
            # Invalid JSON may carry a runtime-specific recorded exception;
            # independently compare both native seams, without normalizing it.
            outcomes = []
            for function in (scenario, foundation):
                try:
                    outcomes.append(("ok", function(*case["args"])))
                except Exception as error:
                    outcomes.append((type(error).__name__, str(error)))
            assert outcomes[0] == outcomes[1], count
        count += 1
    assert count == 879
    return count


def main():
    before = audit()
    coverage = characterize()
    retained = retained_foundation()
    analysis = json.loads(run([TOOL, "analyze", REPO / "rust/reference", "--lang", "python", "--json"]))
    save("analysis.json", analysis)
    mapped = json.loads(run([TOOL, "map", REPO / "rust/reference", "--crates", REPO / "rust", "--check", "--json"]))
    save("port-map.json", mapped)
    assert len(mapped["ports"]) == 9 and not any(port.get("changed_upstream") for port in mapped["ports"])
    assert len(mapped["not_ported"]) == 1 and mapped["not_ported"][0]["unit"] == "ast_bitvector.py"
    # Preserve the retained reference/rust map baseline; publish current tool output at the canonical map path.
    (REPO / "rust/PORT_MAP.md").write_text(run([TOOL, "map", REPO / "rust/reference", "--crates", REPO / "rust", "--check"]), encoding="utf-8")
    assert before == audit()
    report = {"passed": True, "checkpoint": "ADR-017", "kind": "scalar bitvector AST adapter and implementation plan; no Rust extension yet",
              "audit": before, "scenarios": coverage["scenarios"], "operations_per_run": coverage["operations_per_run"],
              "new_node_kinds": len(KINDS), "widths_per_kind": 512, "representations_per_width": 3,
              "reachable_operator_init_errors_observed": 31, "distinct_native_errors": coverage["distinct_native_errors"],
              "prior_foundation_cases_revalidated": retained, "prior_ports": 9, "changed_upstream": 0,
              "next_adapter_without_port": "ast_bitvector.py", "tool_sha256": digest(TOOL),
              "new_gate_diff_bench": "not applicable before approval/implementation; ADR-016 results are historical"}
    artifacts = [path for path in sorted(HERE.rglob("*"))
                 if path.is_file() and not any(part in path.parts for part in ("native-build", "__pycache__"))
                 and path.name != "validation.json"]
    artifacts += [REPO / name for name in (
        "rust/reference/ast_bitvector.py", "rust/ast-bitvector-plan.md",
        "rust/research/ast-bitvector-operators.md")]
    report["artifacts_sha256"] = {path.relative_to(REPO).as_posix(): digest(path) for path in artifacts}
    save("validation.json", report)
    print(json.dumps({key: value for key, value in report.items() if key != "artifacts_sha256"}, indent=2))


if __name__ == "__main__":
    main()
