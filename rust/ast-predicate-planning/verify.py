"""Reproduce the bounded native plan and audit all prior evidence unchanged."""
from collections import Counter, defaultdict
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
from ast_predicate import scenario
from corpus import COMPARISONS, KINDS, workloads
from generate_native import generated_source
from original_tests import collect


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(name, value):
    (HERE/name).write_text(json.dumps(value, indent=2, ensure_ascii=False)+"\n", encoding="utf-8")


def run(args):
    result = subprocess.run(list(map(str, args)), cwd=REPO, capture_output=True,
                            text=True, encoding="utf-8", timeout=60)
    assert result.returncode == 0, (args, result.stdout, result.stderr)
    return result.stdout


def audit():
    assert run(["git", "-C", ORIGINAL, "rev-parse", "HEAD"]).strip() == PIN
    assert not run(["git", "-C", ORIGINAL, "status", "--porcelain"]).strip()
    sources = json.loads((REPO/"rust/source-lock.json").read_text())
    for name, expected in sources.items():
        assert digest(ORIGINAL/name) == expected, name
    baseline = json.loads((HERE/"baseline.json").read_text())["sha256"]
    for name, expected in baseline.items():
        # The canonical map gains the new pending adapter. Preserve its bytes
        # independently; every production/configuration/corpus artifact is exact.
        target = HERE/"prior-PORT_MAP.md" if name == "rust/PORT_MAP.md" else REPO/name
        assert digest(target) == expected, name
    build = HERE/"native-build"
    assert (build/"predicate.cpp").read_text(encoding="utf-8") == generated_source()
    dll = "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
    assert digest(build/"Release/triton.dll") == digest(REPO/"rust/oracle-native/triton.pyd") == dll
    import _ast_predicate_oracle as native
    inventory = {}
    for row in native.source_fingerprints.strip("|").split("|"):
        name, expected = row.split("=")
        assert digest(ORIGINAL/"src/libtriton"/name) == expected, name
        inventory[name] = expected
    save("source-inventory.json", {"commit": PIN, "sha256": inventory})
    return {"commit": PIN, "original_clean": True, "prior_source_hashes": len(sources),
            "retained_artifacts": len(baseline), "native_source_hashes": len(inventory),
            "dll_sha256": dll, "oracle_module_sha256": digest(build/"Release/_ast_predicate_oracle.pyd"),
            "transport_sha256": digest(build/"predicate.cpp")}


def errors_in(value):
    if isinstance(value, dict):
        if "error" in value:
            yield value["error"]
        for child in value.values():
            yield from errors_in(child)
    elif isinstance(value, list):
        for child in value:
            yield from errors_in(child)


def require_identical(case, first, second):
    if first == second:
        return
    a, b = json.loads(first), json.loads(second)
    differences = [{"index": index, "operation": op, "first": x, "second": y}
                   for index, (op, x, y) in enumerate(zip(case["request"]["ops"], a, b)) if x != y]
    raise AssertionError((case["name"], "native runs differ; no normalization", differences))


def reference_checks(case, value):
    states = [row["result"] for op, row in zip(case["request"]["ops"], value) if op["op"] == "node_state"]
    assert len(states) == 12
    # A deeper but observably equivalent root suppresses both descendant updates.
    assert states[:2] == states[2:4], case["name"]
    assert states[4]["logical"] is False, case["name"]
    if case["name"] == "reference-logical-cache-suppression":
        assert not list(errors_in(value)), case["name"]
        assert states[5]["logical"] is False, case["name"]
    else:
        assert list(errors_in(value)) == ["LnotNode::init(): Must take logical nodes arguments."], case["name"]
    assert states[6]["logical"] is True and states[10]["symbolized"] is True, case["name"]


def error_inventory(errors):
    prefixes = tuple(("Bv"+k if k in COMPARISONS[:8] else k.title())+"Node::" for k in KINDS)
    factory_prefixes = tuple("AstContext::"+("bv"+k if k in COMPARISONS[:8] else k) for k in KINDS)
    rows = []
    for filename in ("ast/ast.cpp", "ast/astContext.cpp"):
        for line, text in enumerate((ORIGINAL/"src/libtriton"/filename).read_text().splitlines(), 1):
            match = re.search(r'throw .*?\("([^"]+)"\)', text)
            if not match or not match[1].startswith((*prefixes, *factory_prefixes)):
                continue
            message = match[1]
            if "Not enough memory" in message:
                disposition = "allocation failure excluded"
            elif "array as argument" in message:
                disposition = "arrays deferred"
            else:
                assert errors[message] > 0, (filename, line, message)
                disposition = "observed"
            rows.append({"source": f"src/libtriton/{filename}:{line}", "message": message,
                         "disposition": disposition, "observations": errors[message]})
    assert sum(r["disposition"] == "observed" for r in rows) == 35
    assert sum(r["disposition"] == "arrays deferred" for r in rows) == 11
    return rows


def characterize():
    captured = collect()
    save("original-tests.json", captured["report"])
    cases = list(workloads()) + captured["inputs"]
    assert len({c["name"] for c in cases}) == len(cases)
    errors, areas, actions, kinds = Counter(), Counter(), Counter(), Counter()
    widths = defaultdict(set)
    snapshots = []
    allowed_errors = {"ite-mode-validation-precedence", "mutation-errors-extra-children-and-recovery",
                      "references-parents-copy-unroll-and-mutation", "constructor-errors", "factory-modes-contexts-and-identity"}
    with (HERE/"inputs.jsonl").open("w", encoding="utf-8") as inputs, (HERE/"observations.jsonl").open("w", encoding="utf-8") as output:
        for index, case in enumerate(cases):
            request = json.dumps(case["request"], ensure_ascii=False, separators=(",", ":"))
            first, second = scenario(request), scenario(request)
            require_identical(case, first, second)
            snapshots.append((case, request, first))
            value = json.loads(first)
            assert isinstance(value, list) and len(value) == len(case["request"]["ops"]), (case["name"], value)
            if case["name"] in ("reference-logical-cache-suppression", "reference-logical-error-recovery"):
                reference_checks(case, value)
            if case["area"] == "hash-depth-boundaries":
                target = int(case["name"].rsplit("-", 1)[1])
                depths = [row["result"]["depth"] for op, row in zip(case["request"]["ops"], value) if op["op"] == "node_state"]
                assert depths == [target, target], (case["name"], depths)
            if case["name"].startswith("partial-error-copy-"):
                states = [row["result"] for op, row in zip(case["request"]["ops"], value) if op["op"] == "node_state"]
                projection = lambda state: tuple(state[k] for k in ("type", "width", "value", "hash", "depth", "symbolized", "logical"))
                assert all(projection(state) == projection(states[0]) for state in states[1:4]), case["name"]
            found = list(errors_in(value))
            assert not found or case["area"] in allowed_errors, (case["name"], found)
            errors.update(found)
            areas[case["area"]] += 1
            for op, row in zip(case["request"]["ops"], value):
                actions[op["op"]] += 1
                if op["op"] == "node" and op["kind"] in KINDS:
                    kinds[op["kind"]] += 1
                if op["op"] == "node_state" and "result" in row:
                    state = row["result"]
                    widths[str(state["type"])].add(state["width"])
            inputs.write(json.dumps({"fn": "scenario", "args": [request]}, ensure_ascii=False)+"\n")
            output.write(json.dumps(dict(case, result=value), ensure_ascii=False, separators=(",", ":"))+"\n")
            if index % 300 == 0:
                print(f"native scenarios {index+1}/{len(cases)} twice exact", flush=True)
    # Exercise the complete sequential allocation history again. Pairwise
    # agreement alone missed an address-dependent sibling update before a throw.
    replay_passes = 4
    for replay in range(replay_passes):
        for case, request, expected in snapshots:
            first, second = scenario(request), scenario(request)
            require_identical(case, first, second)
            require_identical(case, expected, first)
        print(f"sequential replay {replay+1}/{replay_passes}: {len(cases)} scenarios twice exact against baseline", flush=True)
    invalid = ("", "null", "[]", "{}", '{"ops":[null]}', '{"ops":[{"op":"unknown"}]}')
    assert all(scenario(request) == '"invalid request"' for request in invalid)
    assert set(kinds) == set(KINDS)
    assert areas["all-widths-signed-boundaries-and-printers"] == 512
    assert areas["exhaustive-small-comparisons"] == 340
    assert areas["hash-depth-boundaries"] == 48
    assert widths["193"] == set(range(1, 513))  # Native ITE type.
    for kind in (61, 67, 73, 79, 103, 107, 109, 113, 163, 167, 181, 197, 211, 223, 227):
        assert widths[str(kind)] == {1}, kind
    result = {"scenarios": len(cases), "runs_per_scenario": 2, "identical": True,
              "sequential_replay_passes": replay_passes, "total_runs_per_scenario": 2*(1+replay_passes),
              "operations_per_run": sum(actions.values()), "areas": dict(areas),
              "actions": dict(sorted(actions.items())), "construction_calls": dict(kinds),
              "new_node_kinds": len(KINDS), "observed_widths_by_node_type": {k: sorted(v) for k, v in widths.items()},
              "distinct_native_errors": len(errors), "errors": dict(sorted(errors.items())),
              "source_error_inventory": error_inventory(errors), "noise_normalization": "none",
              "known_differences": "none", "float_tolerance": "none",
              "status": "native-only characterization; Rust implementation not started"}
    save("coverage.json", result)
    return result


def retained():
    from ast_foundation import scenario as foundation
    from ast_bitvector import scenario as bitvector
    from ast_transform import scenario as transform
    counts = {}
    for name, previous in (("ast-foundation-unit", foundation), ("ast-bitvector-unit", bitvector), ("ast-transform-unit", transform)):
        count = 0
        for line in (REPO/"rust"/name/"cases.jsonl").read_text(encoding="utf-8").splitlines():
            case = json.loads(line)
            outcomes = []
            for function in (scenario, previous):
                try:
                    outcomes.append(("ok", function(*case["args"])))
                except Exception as e:
                    outcomes.append((type(e).__name__, str(e)))
            assert outcomes[0] == outcomes[1], (name, count, outcomes)
            if "ok" in case:
                assert outcomes[0] == ("ok", case["ok"]), (name, count)
            count += 1
        counts[name] = count
    assert counts == {"ast-foundation-unit": 879, "ast-bitvector-unit": 3227, "ast-transform-unit": 2081}
    return counts


def main():
    before = audit()
    coverage = characterize()
    prior = retained()
    analysis = json.loads(run([TOOL, "analyze", REPO/"rust/reference", "--lang", "python", "--json"]))
    save("analysis.json", analysis)
    mapped = json.loads(run([TOOL, "map", REPO/"rust/reference", "--crates", REPO/"rust", "--check", "--json"]))
    save("port-map.json", mapped)
    assert len(mapped["ports"]) == 11 and not any(p.get("changed_upstream") for p in mapped["ports"])
    assert len(mapped["not_ported"]) == 1 and mapped["not_ported"][0]["unit"] == "ast_predicate.py"
    (REPO/"rust/PORT_MAP.md").write_text(run([TOOL, "map", REPO/"rust/reference", "--crates", REPO/"rust", "--check"]), encoding="utf-8")
    assert before == audit()
    report = {"passed": True, "checkpoint": "ADR-021", "kind": "comparison/logical/ITE native planning; implementation pending approval",
              "audit": before, "scenarios": coverage["scenarios"], "operations_per_run": coverage["operations_per_run"],
              "distinct_native_errors": coverage["distinct_native_errors"],
              "sequential_replay_passes": coverage["sequential_replay_passes"],
              "total_runs_per_scenario": coverage["total_runs_per_scenario"],
              "reachable_selected_errors": sum(r["disposition"] == "observed" for r in coverage["source_error_inventory"]),
              "original_test_methods": 3, "independent_native_query_checks": 180,
              "prior_native_cases_revalidated": prior, "existing_ports": 11, "changed_upstream": 0,
              "next_adapter_without_port": "ast_predicate.py", "tool_sha256": digest(TOOL),
              "rust_gate_diff_bench": "not run: no Rust implementation/configuration change in this planning checkpoint"}
    artifacts = [p for p in sorted(HERE.rglob("*")) if p.is_file() and not any(t in p.parts for t in ("native-build", "__pycache__")) and p.name != "validation.json"]
    artifacts += [REPO/n for n in ("rust/reference/ast_predicate.py", "rust/ast-predicate-plan.md", "rust/research/ast-predicate-operators.md",
                                  "rust/DECISIONS.md", "rust/MAP.md", "rust/HANDOFF.md", "rust/PORT_MAP.md")]
    report["artifacts_sha256"] = {p.relative_to(REPO).as_posix(): digest(p) for p in artifacts}
    save("validation.json", report)
    print(json.dumps({k: v for k, v in report.items() if k != "artifacts_sha256"}, indent=2))


if __name__ == "__main__":
    main()
