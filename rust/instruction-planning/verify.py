"""Repeat native evidence, assert independent contracts, preserve old artifacts."""
import ast
from collections import Counter
import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import types
import unittest

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
DLL_SHA = "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
sys.path[:0] = [str(HERE), str(REPO / "rust/reference")]
from instruction import _oracle, scenario
from corpus import workloads, op, state


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(name, value):
    (HERE / name).write_text(json.dumps(value, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")


def run(*args):
    result = subprocess.run(list(map(str, args)), cwd=REPO, capture_output=True, text=True, encoding="utf-8", timeout=180)
    assert result.returncode == 0, (args, result.stdout[-2000:], result.stderr[-2000:])
    return result.stdout.strip()


def errors_in(value):
    if isinstance(value, dict):
        if "error" in value:
            yield value["error"]
        for child in value.values():
            yield from errors_in(child)
    elif isinstance(value, list):
        for child in value:
            yield from errors_in(child)


def check_case(case, actual):
    name, ops = case["name"], case["request"]["ops"]
    assert isinstance(actual, list) and len(actual) == len(ops), (name, actual)
    snapshots = [row["result"] for entry, row in zip(ops, actual) if entry["op"] == "instruction_state"]
    for entry, row in zip(ops, actual):
        if "error" in row:
            assert entry["op"] in {"instruction_opcode", "instruction", "instruction_expression"}, (name, entry, row)
    for snap in snapshots:
        assert snap["next_address"] == hex((int(snap["address"], 16) + snap["size"]) % (1 << 64)), name
        assert len(snap["opcode_buffer"]) == 16
        assert snap["memory_read"] == bool(snap["loads"])
        assert snap["memory_write"] == bool(snap["stores"])
        assert snap["prefixed"] == bool(snap["prefix"])
    if name == "default-and-three-constructors":
        assert snapshots[0]["size"] == 0 and snapshots[0]["opcode_buffer"] == [0] * 16
        assert snapshots[1]["size"] == 3 and snapshots[1]["opcode_buffer"][:3] == [1, 2, 3]
        assert snapshots[2]["next_address"] == "0x0"
    elif name.startswith("opcode-"):
        size = int(name.split("-")[1])
        assert snapshots[0]["opcode_buffer"] == [255] * size + list(range(size, 16))
        assert snapshots[0]["size"] == size and snapshots[1]["size"] == 0
        assert snapshots[0]["opcode_buffer"] == snapshots[1]["opcode_buffer"]
        assert snapshots[1] == snapshots[2]
    elif name.startswith("number-"):
        _, slot, value = name.split("-")
        key = "thread_id" if slot == "thread" else slot
        assert snapshots[0][key] == int(value)
    elif name.startswith("enum-"):
        _, slot, value = name.split("-")
        assert snapshots[0][slot] == int(value)
        assert snapshots[1][slot] == (int(value) if slot == "architecture" else 0)
    elif name.startswith("flags-"):
        flags = name.split("-")[1]
        slots = ("thumb", "branch", "control_flow", "condition_taken", "tainted", "write_back", "update_flag")
        assert [snapshots[0][k] for k in slots] == [c == "1" for c in flags]
        assert [snapshots[1][k] for k in slots] == [flags[0] == "1"] + [False] * 6
    elif name.startswith("disassembly-"):
        text = next(x["value"] for x in ops if x["op"] == "instruction_disassembly")
        assert snapshots[0]["disassembly"] == text
        assert snapshots[0]["text"] == "0x0: " + (text or "<not disassembled>")
        assert snapshots[1]["disassembly"] == text and snapshots[1]["thumb"] is True
        assert snapshots[2]["disassembly"] == ""
    elif name.startswith("assignment-thumb-"):
        assert all(x["thumb"] == name.endswith("-1") for x in snapshots)
        assert snapshots[0] == snapshots[1]
        assert snapshots[2]["architecture"] == 2 and len(snapshots[2]["undefined"]) == 1
    elif name.startswith("effects-"):
        _, slot, area = name.split("-", 2)
        field = {"load": "loads", "store": "stores", "read": "reads", "write": "writes", "immediate": "immediates"}[slot]
        if area == "dedup-and-null":
            assert [len(x[field]) for x in snapshots] == [1, 2, 3, 0]
            assert {None if x["labels"] is None else tuple(x["labels"]) for x in snapshots[2][field]} == {("x",), ("y",), None}
        elif area == "equivalent-key-snapshot":
            assert [len(x[field]) for x in snapshots] == [1, 2, 2, 0]
            first = snapshots[0][field][0]["value"]
            if slot in ("read", "write"):
                assert first["name"] == "arm-288"
            elif slot in ("load", "store"):
                assert first["pc_relative"] == "0x0"
        elif area == "unique-key-order":
            entries = snapshots[0][field]
            assert len(entries) == 4
            if slot in ("read", "write"):
                keys = [x["value"]["id"] for x in entries]
            else:
                # Independently reproduce native hash ordering from operand metadata.
                def combine(seed, value):
                    return (seed ^ (value + 0x9e3779b97f4a7c13 + (seed << 6) + (seed >> 2))) % (1 << 64)
                keys = [combine(combine(0, int(x["value"]["value" if slot == "immediate" else "address"], 16)), 1) for x in entries]
            assert keys == sorted(keys), (name, keys)
    elif name.startswith("removal-"):
        field = {"load": "loads", "store": "stores", "read": "reads", "write": "writes", "immediate": "immediates"}[name.split("-")[1]]
        assert [len(x[field]) for x in snapshots] == [3, 1]
    elif name == "undefined-dedup-clear-assignment":
        assert [len(x["undefined"]) for x in snapshots] == [2, 2, 1, 0]
    elif name.startswith("width-"):
        width = int(name.split("-")[1])
        assert snapshots[0]["reads"][0]["node"]["width"] == width
        assert snapshots[0]["reads"][0]["node"]["value"] == hex((1 << width) - 1)
        assert snapshots[0] == snapshots[1]
        assert not snapshots[2]["reads"] and not snapshots[2]["expressions"]
    elif name.startswith("collision-"):
        field = {"load": "loads", "store": "stores", "immediate": "immediates"}[name.split("-")[1]]
        assert [len(x[field]) for x in snapshots] == [1, 2, 1, 0]
        assert snapshots[0][field][0]["value"]["size" if field != "immediates" else "bits"] == (64 if field != "immediates" else 512)
    elif name == "mutation-shared-node-independent-values":
        assert [s["loads"][0]["node"]["value"] for s in snapshots] == ["0x3", "0x4", "0x4"]
        assert all(s["loads"][0]["value"]["address"] == "0x1000" for s in snapshots)
        states = [r["result"] for entry, r in zip(ops, actual) if entry["op"] == "node_state"]
        assert all(s["parent_count"] == 0 for s in states)
    elif name.startswith("operand-"):
        views = [r["result"] for entry, r in zip(ops, actual) if entry["op"] == "operand_state"]
        tag = {"immediate": 1, "memory": 2, "register": 3}[name.split("-")[1]]
        assert all(x["type"] == tag for x in views)
        assert views[1] == views[2]
        assert views[1]["memory"]["lea"] == ["x"]
        assert views[1]["immediate"]["value"] == "0x7b"
        comparison = next(r["result"] for entry, r in zip(ops, actual) if entry["op"] == "operand_compare")
        assert comparison == {"equal": True, "less": False, "reverse_less": False}
    elif name.startswith("compare-"):
        _, a, b = name.split("-")
        a, b = int(a), int(b)
        # Inputs order: immediate(7,1), immediate(7,2), memory,
        # register(288), register(289); native tag then native value ordering.
        def combined(value, size):
            seed = (value + 0x9e3779b97f4a7c13) % (1 << 64)
            return (seed ^ (size + 0x9e3779b97f4a7c13 + (seed << 6) + (seed >> 2))) % (1 << 64)
        keys = [(1, combined(7, 1)), (1, combined(7, 2)), (2, combined(0x1000, 8)), (3, 288), (3, 289)]
        assert actual[-1]["result"] == {"equal": a == b, "less": keys[a] < keys[b], "reverse_less": keys[b] < keys[a]}
    elif name.startswith("overlap-memory-"):
        _, _, address, delta = name.split("-")
        address, delta = int(address, 16), int(delta)
        target = (address + delta) % (1 << 64)
        expected = (address <= target < (address + 8) % (1 << 64) or target <= address < (target + 1) % (1 << 64))
        assert actual[-1]["result"] == {"read": expected, "write": expected}
    elif name.startswith("overlap-register-"):
        _, _, high, low, parent = name.split("-")
        expected = int(parent) == 288 and int(low) <= 63 and int(high) >= 0
        assert actual[-1]["result"] == {"read": expected, "write": expected}
    elif name.startswith("overlap-immediate-"):
        _, _, value, size = name.split("-")
        assert actual[-1]["result"] == {"read": (int(value), int(size)) == (7, 1), "write": False}
    elif name == "expressions-shared-writeback-sticky-taint":
        assert len(snapshots[0]["expressions"]) == 2
        assert snapshots[0]["expressions"][0]["value"]["disassembly"] == "0x1000: first"
        assert snapshots[1]["expressions"][0]["value"]["disassembly"] == "0x2000: second"
        assert snapshots[1]["expressions"][0]["value"]["address"] == "0x2000"
        assert [s["tainted"] for s in snapshots] == [False, False, False, False, True, True, False, False]
        assert snapshots[-1] == snapshots[-2]
    elif name == "expressions-live-symbolization-and-null-root":
        assert [s["symbolized"] for s in snapshots] == [False, False, True, False, False]
    elif name == "lifetime-assignment-releases-replaced-effects":
        assert [r["result"] for entry, r in zip(ops, actual) if entry["op"] == "alive_node"] == [True, False]
    elif name.startswith("lifetime-"):
        assert [r["result"] for entry, r in zip(ops, actual) if entry["op"] == "alive_node"] == [True, True, False], (name, actual)
    return snapshots


class NativeFixture:
    """Read actual native getters from an explicitly substituted data fixture."""
    def __init__(self, address=None, opcode=None):
        self.ops = [{"op": "instruction", "key": "i", **({"address": address} if address is not None else {}),
                     **({"value": list(opcode)} if opcode is not None else {})}]
        self.queries = 0

    def snapshot(self):
        self.queries += 1
        return _oracle.scenario(self.ops + [state()])[-1]["result"]

    def getOpcode(self):
        x = self.snapshot()
        return bytes(x["opcode_buffer"][:x["size"]])

    def getAddress(self):
        return int(self.snapshot()["address"], 16)

    def __getattr__(self, key):
        mapping = {"getLoadAccess": "loads", "getStoreAccess": "stores", "isMemoryWrite": "memory_write",
                   "isMemoryRead": "memory_read", "isTainted": "tainted", "isPrefixed": "prefixed", "getPrefix": "prefix",
                   "isControlFlow": "control_flow", "isBranch": "branch", "isConditionTaken": "condition_taken",
                   "getThreadId": "thread_id", "getSize": "size", "getDisassembly": "disassembly"}
        return lambda: self.snapshot()[mapping[key]]


def original_methods():
    source = ORIGINAL / "src/testers/unittests/test_instruction.py"
    cls = next(x for x in ast.parse(source.read_text(encoding="utf-8")).body if isinstance(x, ast.ClassDef) and x.name == "TestInstruction")
    names = ("test_memory", "test_taints", "test_prefix", "test_control_flow", "test_condition", "test_thread", "test_size", "test_disassembly", "test_constructor")
    methods = [x for x in cls.body if isinstance(x, ast.FunctionDef) and x.name in names]
    def constructor(*args):
        return NativeFixture(opcode=args[0]) if len(args) == 1 else NativeFixture(address=args[0], opcode=args[1]) if args else NativeFixture()
    namespace = {"Instruction": constructor, "PREFIX": types.SimpleNamespace(X86=types.SimpleNamespace(INVALID=0))}
    exec(compile(ast.Module(body=methods, type_ignores=[]), str(source), "exec"), namespace)
    fixture = NativeFixture(address=0x400000, opcode=b"\x48\x01\xd8")
    fixture.ops += [op("disassembly", value="add rax, rbx")]
    for _ in range(2):
        for name in names:
            test = unittest.TestCase()
            test.inst = fixture
            namespace[name](test)
    return {"source": source.relative_to(ORIGINAL).as_posix(), "source_sha256": digest(source),
            "unchanged_method_bodies": list(names), "runs_per_method": 2, "fixture_native_queries": fixture.queries,
            "fixture_substitution": "x86-processing setUp replaced by direct native Instruction data constructors/address/opcode/disassembly setters. No disassembly, processing, register semantics, Context or x86 execution claimed. Constructor adapter dispatches real native overloads; selected methods need no signed Python address conversion."}


def transport_checks():
    requests = ["", "null", "[]", "{}", "{", '{"ops":null}', '{"ops":[0]}',
                json.dumps({"ops": [{}]}), json.dumps({"ops": [{"op": "missing"}]})]
    for slot, value in (("size", -1), ("size", 1 << 32), ("size", True),
                        ("address", -1), ("address", 1 << 64), ("thread", "0"),
                        ("architecture", 7), ("prefix", 5), ("condition", 16)):
        requests.append(json.dumps({"ops": [{"op": "instruction", "key": "i"}, op("number", slot=slot, value=value)]}))
    for value in ([True], [-1], [256], "aa", [0] * 18):
        requests.append(json.dumps({"ops": [{"op": "instruction", "key": "i"}, op("opcode", value=value)]}))
    requests += [json.dumps({"ops": [{"op": "instruction", "key": "i"}, op("copy", key="copy")]}),
                 json.dumps({"ops": [{"op": "operand", "key": "o", "kind": "invalid"}]}),
                 json.dumps({"ops": [{"op": "instruction", "key": "i"}, op("flag", slot="thumb", value=1)]}),
                 json.dumps({"ops": [{"op": "instruction", "key": "i"}, op("disassembly", value="\ud800")]})]
    for request in requests:
        assert scenario(request) == '"invalid request"', request
    return len(requests)


def main():
    assert run("git", "-C", ORIGINAL, "rev-parse", "HEAD") == PIN
    assert not run("git", "-C", ORIGINAL, "status", "--porcelain")
    bridge = Path(_oracle.__file__)
    assert digest(bridge.parent / "triton.dll") == DLL_SHA
    spec = importlib.util.spec_from_file_location("_instruction_generator_check", HERE / "generate_native.py")
    generator = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(generator)
    assert (HERE / "native-build/instruction.cpp").read_text(encoding="utf-8") == generator.generated_source()
    fingerprints = {}
    for row in _oracle.source_fingerprints.strip("|").split("|"):
        name, expected = row.split("=")
        assert digest(ORIGINAL / "src/libtriton" / name) == expected
        fingerprints["src/libtriton/" + name] = expected
    locked = json.loads((REPO / "rust/source-lock.json").read_text())
    for name, expected in locked.items():
        assert digest(ORIGINAL / name) == expected, name
    for name in ("src/testers/unittests/test_instruction.py", "src/libtriton/bindings/python/objects/pyInstruction.cpp", "src/libtriton/includes/triton/archEnums.hpp"):
        fingerprints[name] = digest(ORIGINAL / name)
    compiler = Path("C:/Program Files (x86)/Microsoft Visual Studio/18/BuildTools/VC/Tools/MSVC/14.51.36231/include")
    save("source-inventory.json", {"commit": PIN, "sha256": fingerprints,
                                   "native_pair_pointer_comparator_sha256": {str(compiler / name): digest(compiler / name) for name in ("utility", "memory")}})

    cases = list(workloads())
    assert len({c["name"] for c in cases}) == len(cases)
    operations, errors, areas = Counter(), Counter(), Counter()
    inputs, observations, kinds = [], [], set()
    for case in cases:
        request = json.dumps(case["request"], ensure_ascii=False, separators=(",", ":"))
        repeated = [scenario(request) for _ in range(10)]
        assert all(x == repeated[0] for x in repeated), (case["name"], "native projection noise")
        actual = json.loads(repeated[0])
        snapshots = check_case(case, actual)
        for snap in snapshots:
            kinds.update(x["node"]["type"] for x in snap["reads"] if x["node"] is not None)
        operations.update(x["op"] for x in case["request"]["ops"])
        areas[case["area"]] += 1
        errors.update(errors_in(actual))
        inputs.append({"fn": "scenario", "args": [request]})
        observations.append({**case, "actual": actual})
    for name, rows in (("inputs.jsonl", inputs), ("observations.jsonl", observations)):
        (HERE / name).write_text("".join(json.dumps(x, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n" for x in rows), encoding="utf-8")
    expected_errors = {"Instruction::setOpcode(): Invalid size (too big).",
                       "Instruction::addSymbolicExpression(): Cannot add a null expression.",
                       "SymbolicExpression::getFormattedComment(): No AST defined.",
                       "SymbolicExpression::getFormattedId(): No AST defined.",
                       "SymbolicExpression::getAst(): No AST defined.",
                       "SymbolicExpression::getFormattedExpression(): No AST defined."}
    assert set(errors) == expected_errors, dict(errors)
    assert len(kinds) == 55
    original = original_methods()
    save("original-tests.json", original)
    malformed = transport_checks()
    historical = {}
    for unit in ("ast-foundation", "ast-bitvector", "ast-transform", "ast-predicate", "ast-statement", "ast-array", "path-constraint"):
        count = 0
        for line in (REPO / f"rust/{unit}-unit/cases.jsonl").read_text(encoding="utf-8").splitlines():
            saved = json.loads(line)
            assert scenario(saved["args"][0]) == saved["ok"], (unit, count)
            count += 1
        historical[unit] = count
    # Keep the existing numeric adapter and its exact Rust proof untouched.
    # It is not routed through an Instruction seam, so report no new numeric diff.
    mapped = json.loads(run("rust-anything", "map", REPO / "rust/reference", "--crates", REPO / "rust", "--check", "--json"))
    assert len(mapped["ports"]) == 15 and not any(x.get("changed_upstream") for x in mapped["ports"])
    assert [x["unit"] for x in mapped["not_ported"]] == ["instruction.py"]
    save("port-map.json", mapped)
    baseline = json.loads((HERE / "baseline.json").read_text())["sha256"]
    changed = {name: {"before": expected, "after": digest(REPO / name)} for name, expected in baseline.items() if digest(REPO / name) != expected}
    permitted = {"rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md", "rust/GLOSSARY.md", "rust/PORT_MAP.md"}
    assert not set(changed) - permitted, changed
    save("preservation.json", {"baseline_artifacts": len(baseline), "changed_artifacts": changed,
                               "production_sources_manifests_lockfiles_recordings_bindings_previous_reports_unchanged": True})
    coverage = {"scenarios": len(cases), "operations_per_run": sum(operations.values()), "runs_per_scenario": 10,
                "areas": dict(areas), "operations": dict(operations), "native_errors": dict(errors), "ast_types": sorted(kinds),
                "retained_exact_native_cases": historical, "original_methods": original,
                "invalid_transport_requests": malformed,
                "projection_boundary": "Native primary-key order is exact. Within equivalent first keys, report labelled-node membership in deterministic label order; native pointer-dependent tie iteration is deliberately unobserved and no portable order equivalence is claimed. Copy constructor Thumb is explicitly set before reads. These boundaries require plan approval before Rust implementation."}
    save("coverage.json", coverage)
    artifacts = [p for p in HERE.rglob("*") if p.is_file() and not any(x in p.parts for x in ("native-build", "__pycache__")) and p.name != "validation.json"]
    artifacts += [REPO / "rust/reference/instruction.py", REPO / "rust/research/instruction-contracts.md", REPO / "rust/instruction-plan.md"]
    save("validation.json", {"passed": True, "checkpoint": "Instruction/OperandWrapper native planning; no Rust implementation",
                             "rust_implementation_started": False, "fresh_rust_gate_diff_benchmark_claimed": False,
                             "original": {"commit": PIN, "clean": True, "dll_sha256": DLL_SHA, "source_lock_hashes": len(locked),
                                          "compiled_native_source_fingerprints": len(_oracle.source_fingerprints.strip("|").split("|")),
                                          "source_and_test_inventory_entries": len(fingerprints)},
                             "oracle_sha256": digest(bridge), "native_observations": coverage,
                             "preservation": {"baseline_artifacts": len(baseline), "changed_paths": sorted(changed)},
                             "artifacts_sha256": {p.relative_to(REPO).as_posix(): digest(p) for p in artifacts if p.exists()},
                             "checkpoint_docs_sha256": {name: digest(REPO / name) for name in sorted(permitted)}})
    print(json.dumps({"passed": True, "scenarios": len(cases), "operations_per_run": sum(operations.values()), "repetitions": 10,
                      "ast_kinds": len(kinds), "retained": historical, "errors": dict(errors), "original_methods": len(original["unchanged_method_bodies"]),
                      "baseline_artifacts": len(baseline), "baseline_changed": sorted(changed)}, ensure_ascii=False))


if __name__ == "__main__":
    main()
