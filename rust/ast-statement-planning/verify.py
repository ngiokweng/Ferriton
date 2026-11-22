"""Reproduce the native planning evidence and audit the preceding checkpoint."""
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
from ast_statement import scenario
from corpus import KINDS, TYPES, workloads
from generate_native import generated_source
from original_tests import collect, base


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(name, value):
    (HERE / name).write_text(json.dumps(value, indent=2, ensure_ascii=False)+"\n", encoding="utf-8")


def run(args):
    result = subprocess.run(list(map(str, args)), cwd=REPO, capture_output=True,
                            text=True, encoding="utf-8", timeout=90)
    assert result.returncode == 0, (args, result.stdout, result.stderr)
    return result.stdout


def audit():
    assert run(["git", "-C", ORIGINAL, "rev-parse", "HEAD"]).strip() == PIN
    assert not run(["git", "-C", ORIGINAL, "status", "--porcelain"]).strip()
    locked = json.loads((REPO / "rust/source-lock.json").read_text())
    for name, expected in locked.items():
        assert digest(ORIGINAL / name) == expected, name
    baseline = json.loads((HERE / "baseline.json").read_text())["sha256"]
    archived = {"rust/"+n for n in ("MAP.md", "DECISIONS.md", "HANDOFF.md", "PORT_MAP.md")}
    for name, expected in baseline.items():
        target = HERE / "before" / name if name in archived else REPO / name
        assert digest(target) == expected, name
    build = HERE / "native-build"
    assert (build / "statement.cpp").read_text(encoding="utf-8") == generated_source()
    dll = "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
    assert digest(build / "Release/triton.dll") == digest(REPO / "rust/oracle-native/triton.pyd") == dll
    import _ast_statement_oracle as native
    inventory = {}
    for row in native.source_fingerprints.strip("|").split("|"):
        name, expected = row.split("=")
        assert digest(ORIGINAL / "src/libtriton" / name) == expected, name
        inventory[name] = expected
    save("source-inventory.json", {"commit": PIN, "sha256": inventory})
    return {"commit": PIN, "original_clean": True, "prior_source_hashes": len(locked),
            "retained_artifacts": len(baseline), "archived_checkpoint_documents": len(archived),
            "artifacts_unchanged_at_existing_path": len(baseline)-len(archived),
            "native_source_hashes": len(inventory), "dll_sha256": dll,
            "oracle_module_sha256": digest(build / "Release/_ast_statement_oracle.pyd"),
            "transport_sha256": digest(build / "statement.cpp")}


def errors_in(value):
    if isinstance(value, dict):
        if "error" in value:
            yield value["error"]
        for child in value.values():
            yield from errors_in(child)
    elif isinstance(value, list):
        for child in value:
            yield from errors_in(child)


def inventory(errors):
    prefixes = tuple(kind.title()+"Node::init():" for kind in KINDS)
    rows = []
    files = ("ast/ast.cpp", "ast/representations/astSmtRepresentation.cpp",
             "ast/representations/astPythonRepresentation.cpp", "ast/representations/astPcodeRepresentation.cpp")
    for filename in files:
        for line, text in enumerate((ORIGINAL / "src/libtriton" / filename).read_text().splitlines(), 1):
            match = re.search(r'throw .*?\("([^"]+)"\)', text)
            if not match or not (match[1].startswith(prefixes) or "print(DeclareNode): Invalid sort." in match[1]):
                continue
            assert errors[match[1]] > 0, (filename, line, match[1])
            rows.append({"source": f"src/libtriton/{filename}:{line}", "message": match[1],
                         "observations": errors[match[1]], "disposition": "observed"})
    assert len(rows) == 13 and sum("Node::init():" in r["message"] for r in rows) == 10
    return rows


def require_identical(case, expected, actual):
    if expected == actual:
        return
    a, b = json.loads(expected), json.loads(actual)
    if isinstance(a, list) and isinstance(b, list):
        detail = [{"index": i, "operation": op, "expected": x, "actual": y}
                  for i, (op, x, y) in enumerate(zip(case["request"]["ops"], a, b)) if x != y]
    else:
        detail = [a, b]
    raise AssertionError((case["name"], "native observations differ; no normalization", detail))


def characterize():
    original = collect()
    save("original-tests.json", original["report"])
    cases = list(workloads()) + original["inputs"]
    assert len({case["name"] for case in cases}) == len(cases)
    errors, areas, actions, kinds = Counter(), Counter(), Counter(), Counter()
    widths = defaultdict(set)
    snapshots = []
    with (HERE / "inputs.jsonl").open("w", encoding="utf-8") as inputs, (HERE / "observations.jsonl").open("w", encoding="utf-8") as output:
        for index, case in enumerate(cases):
            request = json.dumps(case["request"], ensure_ascii=False, separators=(",", ":"))
            first, second = scenario(request), scenario(request)
            require_identical(case, first, second)
            value = json.loads(first)
            assert isinstance(value, list) and len(value) == len(case["request"]["ops"]), (case["name"], value)
            found = list(errors_in(value))
            assert not found or case["area"] in {"constructor-errors", "mutation-errors-extra-children-and-recovery",
                                                "vector-list-order-repeated-binders", "let-metadata-logical-type-and-no-substitution",
                                                "explicit-ancestor-init-and-extra-symbolization"}, (case["name"], found)
            snapshots.append((case, request, first))
            errors.update(found)
            areas[case["area"]] += 1
            for op, row in zip(case["request"]["ops"], value):
                actions[op["op"]] += 1
                if op["op"] == "node" and op["kind"] in KINDS:
                    kinds[op["kind"]] += 1
                if op["op"] == "node_state" and isinstance(row.get("result"), dict):
                    state = row["result"]
                    if state["type"] in TYPES.values():
                        widths[str(state["type"])].add(state["width"])
            if case["area"] == "hash-depth-boundaries":
                target = 1 if "string" in case["name"] else int(case["name"].rsplit("-", 1)[1])
                assert value[-1]["result"]["depth"] == target, case["name"]
            if case["area"] == "unmasked-let-body-caches":
                initial = [row["result"] for op, row in zip(case["request"]["ops"], value) if op["op"] == "node_state"][:4]
                assert initial[0]["value"] == initial[1]["value"] == initial[2]["value"]
                assert int(initial[1]["value"], 16) > (1 << initial[1]["width"])-1
            inputs.write(json.dumps({"fn": "scenario", "args": [request]}, ensure_ascii=False)+"\n")
            output.write(json.dumps(dict(case, result=value), ensure_ascii=False, separators=(",", ":"))+"\n")
            if index % 200 == 0:
                print(f"native {index+1}/{len(cases)} scenarios twice exact", flush=True)
    for replay in range(4):
        for case, request, expected in snapshots:
            first, second = scenario(request), scenario(request)
            require_identical(case, first, second)
            require_identical(case, expected, first)
        print(f"sequential history {replay+1}/4: {len(cases)} scenarios twice exact", flush=True)
    for invalid in ("", "null", "[]", "{}", '{"ops":[null]}', '{"ops":[{"op":"unknown"}]}'):
        assert scenario(invalid) == '"invalid request"'
    assert set(kinds) == set(KINDS)
    assert areas["all-widths-and-printers"] == 512
    assert widths["157"] == set(range(1, 513)) and widths["199"] == set(range(513))
    assert widths["3"] == widths["179"] == {1}
    assert widths["149"] == widths["233"] == {0}
    coverage = {"scenarios": len(cases), "operations_per_run": sum(actions.values()),
                "total_runs_per_scenario": 10, "sequential_paired_replays": 4,
                "areas": dict(areas), "actions": dict(sorted(actions.items())), "construction_calls": dict(kinds),
                "new_node_kinds": len(KINDS), "observed_widths_by_type": {k: sorted(v) for k, v in widths.items()},
                "distinct_native_errors": len(errors), "errors": dict(sorted(errors.items())),
                "source_error_inventory": inventory(errors), "reachable_selected_init_errors": 10,
                "selected_printer_error_sites": 3, "normalization": "none", "known_differences": "none",
                "float_tolerance": "none", "status": "native characterization; no Rust implementation yet"}
    save("coverage.json", coverage)
    return coverage


def string_boundary():
    ctx = base.triton.TritonContext(base.triton.ARCH.AARCH64).getAstContext()
    checked, nul = 0, []
    for text in ("", "a", "é", "中", "🙂", "\U0010ffff", "e\u0301", "line\n\"\\", "a\x00b", "\x00tail"):
        request = {"ops": [{"op": "context", "key": "c"},
                           {"op": "node", "ctx": "c", "kind": "string", "key": "s", "value": text},
                           {"op": "node_state", "node": "s", "render": True}]}
        state = json.loads(scenario(json.dumps(request, ensure_ascii=False)))[-1]["result"]
        native = ctx.string(text)
        assert state["string"] == state["text"] == text
        if "\x00" not in text:
            assert native.getHash() == int(state["hash"], 16)
            assert native.getString() == str(native) == text
            checked += 1
        else:
            assert native.getString() == str(native) == text.split("\x00")[0]
            nul.append({"input": text, "cpp_payload": state["string"], "python_payload": native.getString(),
                        "reason": "Python constructor uses a NUL-terminated C string; C++ std::string/stream preserves lengths"})
    report = {"independent_python_cpp_string_checks": checked, "explicit_python_transport_nul_observations": nul,
              "proposed_core_contract": "native C++ valid UTF-8 bytes, including embedded NUL; do not reproduce Python transport truncation in the typed core",
              "target": "current Windows/MSVC signed-char oracle; additional platforms need separate decisions"}
    save("string-boundary.json", report)
    return report


def retained():
    from ast_foundation import scenario as foundation
    from ast_bitvector import scenario as bitvector
    from ast_transform import scenario as transform
    from ast_predicate import scenario as predicate
    counts = {}
    for name, old in (("ast-foundation-unit", foundation), ("ast-bitvector-unit", bitvector),
                      ("ast-transform-unit", transform), ("ast-predicate-unit", predicate)):
        count = 0
        with (REPO / "rust" / name / "cases.jsonl").open(encoding="utf-8") as source:
            for line in source:
                case = json.loads(line)
                outcomes = []
                for function in (scenario, old):
                    try:
                        outcomes.append(("ok", function(*case["args"])))
                    except Exception as error:
                        outcomes.append((type(error).__name__, str(error)))
                assert outcomes[0] == outcomes[1], (name, count, outcomes)
                if "ok" in case:
                    assert outcomes[0] == ("ok", case["ok"]), (name, count)
                count += 1
        counts[name] = count
        print(f"retained {name}: {count} exact native cases", flush=True)
    assert counts == {"ast-foundation-unit": 879, "ast-bitvector-unit": 3227, "ast-transform-unit": 2081, "ast-predicate-unit": 1554}
    return counts


def write_validation(before, coverage, strings, prior):
    report = {"passed": True, "checkpoint": "ADR-023", "kind": "six-kind statement/binding native planning; implementation pending approval",
              "audit": before, "scenarios": coverage["scenarios"], "operations_per_run": coverage["operations_per_run"],
              "total_runs_per_scenario": coverage["total_runs_per_scenario"], "distinct_native_errors": coverage["distinct_native_errors"],
              "reachable_selected_init_errors": 10, "selected_printer_error_sites": 3,
              "original_test_methods": 3, "independent_native_query_checks": 1032,
              "string_boundary": strings, "prior_native_cases_revalidated": prior,
              "existing_ports": 12, "changed_upstream": 0, "next_adapter_without_port": "ast_statement.py",
              "tool_sha256": digest(TOOL), "rust_gate_diff_bench": "not run: production Rust/configuration unchanged; ADR-022 results remain historical"}
    artifacts = [p for p in sorted(HERE.rglob("*")) if p.is_file() and not any(t in p.parts for t in ("native-build", "__pycache__")) and p.name != "validation.json"]
    artifacts += [REPO / n for n in ("rust/reference/ast_statement.py", "rust/research/ast-statement-operators.md",
                                     "rust/ast-statement-plan.md", "rust/DECISIONS.md", "rust/MAP.md", "rust/HANDOFF.md", "rust/PORT_MAP.md")]
    report["artifacts_sha256"] = {p.relative_to(REPO).as_posix(): digest(p) for p in artifacts}
    save("validation.json", report)
    print(json.dumps({k: v for k, v in report.items() if k != "artifacts_sha256"}, indent=2))


def main():
    before = audit()
    coverage = characterize()
    strings = string_boundary()
    prior = retained()
    analysis = json.loads(run([TOOL, "analyze", REPO / "rust/reference", "--lang", "python", "--json"]))
    save("analysis.json", analysis)
    mapped = json.loads(run([TOOL, "map", REPO / "rust/reference", "--crates", REPO / "rust", "--check", "--json"]))
    save("port-map.json", mapped)
    assert len(mapped["ports"]) == 12 and not any(port.get("changed_upstream") for port in mapped["ports"])
    assert len(mapped["not_ported"]) == 1 and mapped["not_ported"][0]["unit"] == "ast_statement.py"
    (REPO / "rust/PORT_MAP.md").write_text(run([TOOL, "map", REPO / "rust/reference", "--crates", REPO / "rust", "--check"]), encoding="utf-8")
    assert before == audit()
    write_validation(before, coverage, strings, prior)


if __name__ == "__main__":
    main()
