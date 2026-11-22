"""Reproduce the AST design evidence; this is not a Rust gate or recording.

Run from Ferriton: python rust/ast-planning/inspect_graph.py
Build native/ with CMake first, as documented in README.md.
"""
import gc
import hashlib
import json
from pathlib import Path
import subprocess
import sys


HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def save(name, value):
    (HERE / name).write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")


def run(command):
    result = subprocess.run([str(x) for x in command], cwd=REPO, capture_output=True, text=True,
                            encoding="utf-8", errors="replace", timeout=60)
    if result.returncode:
        raise RuntimeError(f"{command}: {result.returncode}\n{result.stdout}\n{result.stderr}")
    return result.stdout


def source_audit():
    assert run(["git", "-C", ORIGINAL, "rev-parse", "HEAD"]).strip() == PIN
    assert not run(["git", "-C", ORIGINAL, "status", "--porcelain"]).strip()
    previous = json.loads((REPO / "rust/source-lock.json").read_text())
    assert all(digest(ORIGINAL / name) == sha for name, sha in previous.items())
    baseline = json.loads((HERE / "baseline.json").read_text())["sha256"]
    assert all(digest(REPO / name) == sha for name, sha in baseline.items()), "prior artifacts changed"

    inventory = {}
    for row in json.loads((REPO / "rust/semantics-planning/source-inventory.json").read_text())["files"]:
        if any(token in row for token in ("/ast/", "ast", "symbolicExpression", "memoryAccess",
                                         "operandWrapper", "instruction", "callbacks")):
            inventory[row] = {"sha256": digest(ORIGINAL / row),
                              "lines": len((ORIGINAL / row).read_text(encoding="utf-8").splitlines())}
    for path in sorted((ORIGINAL / "src/testers/unittests").glob("test_ast*")):
        if path.is_file():
            inventory[path.relative_to(ORIGINAL).as_posix()] = {
                "sha256": digest(path), "lines": len(path.read_text(encoding="utf-8").splitlines())}
    save("source-inventory.json", {"commit": PIN, "files": inventory,
                                   "purpose": "Selected primary-source evidence, not a C++ analyzer graph"})
    return {"original_commit": PIN, "original_worktree_clean": True,
            "prior_source_hashes_matched": len(previous), "retained_artifacts": len(baseline),
            "selected_source_files": len(inventory)}


def python_observations():
    sys.path.insert(0, str(REPO / "rust/oracle-native"))
    import triton
    module = Path(triton.__file__).resolve()
    assert module.parent == (REPO / "rust/oracle-native").resolve()
    assert digest(module) == "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"

    def fresh():
        ctx = triton.TritonContext(triton.ARCH.AARCH64)
        return ctx, ctx.getAstContext()

    def node(value):
        return {"type": value.getType(), "width": value.getBitvectorSize(),
                "value": str(value.evaluate()), "hash": str(value.getHash()), "depth": value.getLevel(),
                "symbolized": value.isSymbolized(), "logical": value.isLogical(),
                "array": value.isArray(), "text": str(value), "children": len(value.getChildren())}

    def failure(action):
        try:
            action()
        except TypeError as error:
            return "TypeError: " + str(error)
        raise AssertionError("expected native failure")

    def once():
        rows = {}
        ctx, ast = fresh()
        sym = ctx.newSymbolicVariable(8)
        var = ast.variable(sym)
        parent = ast.bvadd(var, var)
        initial = {"parents": len(var.getParents()), "node": node(parent)}
        parent.setChild(0, ast.bv(3, 8))
        ctx.setConcreteVariableValue(sym, 7)
        assert parent.evaluate() == 10
        changed = node(parent)
        del parent
        gc.collect()
        assert not var.getParents()
        rows["repeated_child_and_release"] = {"initial": initial, "changed": changed, "parents_after_drop": 0}

        ctx, ast = fresh()
        sym = ctx.newSymbolicVariable(8)
        var = ast.variable(sym)
        shared = ast.bvadd(var, ast.bv(2, 8))
        left = ast.bvxor(shared, ast.bv(1, 8))
        right = ast.bvadd(shared, shared)
        root = ast.bvadd(left, right)
        ctx.setConcreteVariableValue(sym, 7)
        assert root.evaluate() == 26
        rows["diamond_update"] = {"root": node(root), "shared_parent_count": len(shared.getParents())}

        ctx, ast = fresh()
        root = ast.bvadd(ast.bv(1, 8), ast.bv(2, 8))
        before = node(root)
        index_error = failure(lambda: root.setChild(7, ast.bv(3, 16)))
        width_error = failure(lambda: root.setChild(0, ast.bv(3, 16)))
        after = node(root)
        assert root.getChildren()[0].getBitvectorSize() == 16 and root.evaluate() == 3
        root.setChild(0, ast.bv(4, 8))
        assert root.evaluate() == 6
        rows["failed_set_child_commits_edge"] = {"before": before, "invalid_index": index_error,
            "width_error": width_error, "after": after, "child_width_after_error": 16, "recovered": node(root)}

        ctx, ast = fresh()
        sym = ctx.newSymbolicVariable(8)
        var = ast.variable(sym)
        old = ast.bvadd(var, ast.bv(2, 8))
        expression = ctx.newSymbolicExpression(old, "shape")
        reference = ast.reference(expression)
        before = node(reference)
        replacement = ast.bvadd(ast.bvadd(var, ast.bv(1, 8)), ast.bv(1, 8))
        expression.setAst(replacement)
        unchanged_cache = node(reference)
        assert reference.getLevel() == before["depth"] and str(reference.getHash()) == before["hash"]
        ctx.setConcreteVariableValue(sym, 7)
        assert reference.evaluate() == 9
        rows["set_ast_equal_properties"] = {"before": before, "after": unchanged_cache,
            "after_variable_update": node(reference), "old_root_parents": len(old.getParents()),
            "new_root_parents": len(replacement.getParents())}

        ctx, ast = fresh()
        expression = ctx.newSymbolicExpression(ast.bv(1, 8))
        reference = ast.reference(expression)
        parent = ast.bvadd(reference, ast.bv(2, 8))
        error = failure(lambda: expression.setAst(ast.bv(4, 16)))
        assert expression.getAst().getBitvectorSize() == 16 and parent.evaluate() == 3
        rows["failed_set_ast_commits_root"] = {"error": error, "expression_root": node(expression.getAst()),
                                               "reference": node(reference), "parent": node(parent)}

        ctx, ast = fresh()
        sym = ctx.newSymbolicVariable(8)
        var = ast.variable(sym)
        expression = ctx.newSymbolicExpression(ast.bvadd(var, ast.bv(2, 8)))
        original = ast.bvxor(ast.reference(expression), var)
        duplicate = ast.duplicate(expression.getAst())
        unrolled = ast.unroll(original)
        ctx.setConcreteVariableValue(sym, 7)
        initial = [n.evaluate() for n in (original, duplicate, unrolled)]
        expression.setAst(ast.bvadd(var, ast.bv(4, 8)))
        final = [n.evaluate() for n in (original, duplicate, unrolled)]
        assert initial == [14, 9, 14] and final == [12, 9, 14]
        rows["copy_unroll_and_reference"] = {"before_replacement": initial, "after_replacement": final,
                                           "nodes": [node(n) for n in (original, duplicate, unrolled)]}

        ctx, ast = fresh()
        sym = ctx.newSymbolicVariable(8)
        temporary = ast.variable(sym)
        del temporary
        gc.collect()
        error = failure(lambda: ast.variable(sym))
        assert error.endswith("This symbolic variable is dead.")
        rows["dead_variable_tombstone"] = {"error": error}

        ctx, ast = fresh()
        sym = ctx.newSymbolicVariable(8, "alias")
        var = ast.variable(sym)
        expression = ctx.newSymbolicExpression(ast.bvadd(var, ast.bv(2, 8)), "comment")
        reference = ast.reference(expression)
        formats = []
        for mode in (triton.AST_REPRESENTATION.SMT, triton.AST_REPRESENTATION.PYTHON,
                     triton.AST_REPRESENTATION.PCODE):
            ctx.setAstRepresentationMode(mode)
            formats.append({"mode": mode, "expression": str(expression), "reference": str(reference)})
        rows["representation_is_context_state"] = formats

        ctx, ast = fresh()
        ordinary = ast.bvadd(ast.bv(1, 8), ast.bv(2, 8))
        ctx.setMode(triton.MODE.CONSTANT_FOLDING, True)
        folded = ast.bvadd(ast.bv(1, 8), ast.bv(2, 8))
        assert ordinary.getType() != folded.getType() and folded.evaluate() == 3
        ctx.setMode(triton.MODE.CONSTANT_FOLDING, False)
        ctx.setMode(triton.MODE.AST_OPTIMIZATIONS, True)
        sym = ctx.newSymbolicVariable(8)
        var = ast.variable(sym)
        optimized = ast.bvadd(var, ast.bv(0, 8))
        assert optimized.getType() == var.getType()
        rows["modes_change_shape"] = {"ordinary": node(ordinary), "folded": node(folded),
                                      "optimized": node(optimized)}

        ctx, ast = fresh()
        survivor = ast.bv(7, 8)
        del ctx, ast
        gc.collect()
        assert survivor.evaluate() == 7
        rows["node_outlives_context_handle"] = node(survivor)
        return rows

    first, second = once(), once()
    assert first == second, "native design observations differed between runs"
    return {"module": str(module), "module_sha256": digest(module), "build": triton.VERSION.BUILD,
            "scenario_count": len(first), "runs": 2, "identical": True, "observations": first,
            "limits": ["Planning probes, not rust-anything cases or Rust differential evidence.",
                       "Parent counts observe membership only; no pointer-dependent ordering is normalized.",
                       "No deep-anchor/cycle or full AST node-family equivalence is established."]}


def native_observations():
    build = HERE / "native-build/Release"
    expected_dll = REPO / "rust/oracle-native/triton-507-build/src/libtriton/Release/triton.dll"
    assert digest(build / "triton.dll") == digest(expected_dll)
    original_test = ORIGINAL / "src/testers/unittests/test_ast_lifetime.cpp"
    original_text = original_test.read_text(encoding="utf-8")
    generated = HERE / "native-build/test_ast_lifetime_arm.cpp"
    assert generated.read_text(encoding="utf-8") == original_text.replace("ARCH_X86_64", "ARCH_AARCH64")
    assert original_text.count("ARCH_X86_64") == 6
    outputs = {}
    for exe in ("ast_lifetime", "ast_graph_probe"):
        first, second = run([build / (exe + ".exe")]), run([build / (exe + ".exe")])
        assert first == second
        outputs[exe] = {"runs": 2, "identical": True, "stdout": first,
                        "exe_sha256": digest(build / (exe + ".exe"))}
    assert "6/6 tests passed" in outputs["ast_lifetime"]["stdout"]
    graph_rows = outputs["ast_graph_probe"]["stdout"].splitlines()
    assert len(graph_rows) == 16 and all(row.endswith("=true") for row in graph_rows)
    return {"lifetime_tests": 6, "graph_assertions": len(graph_rows), "outputs": outputs,
            "native_dll_sha256": digest(expected_dll), "lifetime_original_sha256": digest(original_test),
            "native_import_library_sha256": digest(expected_dll.with_suffix(".lib")),
            "probe_source_sha256": digest(HERE / "native/graph_probe.cpp"),
            "probe_cmake_sha256": digest(HERE / "native/CMakeLists.txt"),
            "lifetime_generated_sha256": digest(generated),
            "fixture_change": "Exactly six ARCH_X86_64 -> ARCH_AARCH64 substitutions in generated copy; ARM-only Capstone.",
            "limits": "Native oracle evidence only; there is no Rust graph implementation under test."}


def main():
    provenance = source_audit()
    python_report = python_observations()
    save("python-observations.json", python_report)
    native_report = native_observations()
    save("native-observations.json", native_report)
    port_map = json.loads(run(["rust-anything", "map", REPO / "rust/reference",
                              "--crates", REPO / "rust", "--check", "--json"]))
    save("port-map.json", port_map)
    changed = [p for p in port_map["ports"] if p.get("changed_upstream")]
    assert not changed
    assert len(port_map["ports"]) == 8 and not port_map["not_ported"]
    # Recheck preservation after native workloads and tool execution.
    assert provenance == source_audit()
    report = {"passed": True, "kind": "AST/expression design checkpoint; no new Rust port",
              "provenance": provenance, "python_scenarios": python_report["scenario_count"],
              "native_lifetime_tests": native_report["lifetime_tests"],
              "native_graph_assertions": native_report["graph_assertions"], "runs_per_workload": 2,
              "adapter_ports": len(port_map["ports"]), "changed_upstream": 0,
              "new_rust_gate": "not applicable: production sources unchanged",
              "prior_gate_results": "Historical ADR-012 evidence retained; not represented as rerun.",
              "open": ["Approve binding-free numeric/modes/variable integration as next implementation unit.",
                       "Record full graph/reference/error corpus before graph implementation.",
                       "Deep anchors/garbage, cycles, mixed contexts and pointer-dependent ordering require further characterization."]}
    save("validation.json", report)
    print(json.dumps(report, indent=2))


if __name__ == "__main__":
    main()
