"""Capture unchanged in-domain original scalar-bitvector test methods.

The retained foundation capture is imported under a private module name and
extended, never rewritten. Four original division/remainder tests also build
SX/ZX nodes: they run natively without capture because those node families are
outside this checkpoint. The original evaluator has no test_urem method.
"""
from collections import Counter
import importlib.util
import json
from pathlib import Path
import sys


HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
_base_path = REPO / "rust/ast-foundation-planning/original_tests.py"
_spec = importlib.util.spec_from_file_location(
    "_ferriton_bitvector_foundation_test_capture", _base_path,
)
_base = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_base)
sys.path.insert(0, str(REPO / "rust/reference"))
from ast_bitvector import scenario

# Only this private imported module uses the extended adapter. Its retained
# source and the public ast_foundation module remain unchanged.
_base.scenario = scenario

BINARY = (
    "and", "ashr", "lshr", "mul", "nand", "nor", "or", "sdiv", "shl",
    "smod", "srem", "sub", "udiv", "urem", "xnor", "add", "xor",
)
UNARY = ("neg", "not")
CAPTURED = (
    "test_sub", "test_or", "test_and", "test_nand", "test_nor", "test_xnor",
    "test_mul", "test_neg", "test_not", "test_ashr", "test_lshr", "test_shl",
)
NATIVE_ONLY = ("test_sdiv", "test_udiv", "test_smod", "test_srem")


class ObservedAst(_base.ObservedAst):
    def binary(self, kind, left, right, native=None):
        assert kind in BINARY, kind
        if native is None:
            native = getattr(self.native, "bv" + kind)(left.native, right.native)
        return self.capture.wrap(native, self, {
            "op": "node", "ctx": "c0", "kind": kind,
            "left": left.key, "right": right.key,
        })

    def unary(self, kind, node):
        assert kind in UNARY, kind
        native = getattr(self.native, "bv" + kind)(node.native)
        return self.capture.wrap(native, self, {
            "op": "node", "ctx": "c0", "kind": kind, "node": node.key,
        })

    def __getattr__(self, name):
        kind = name.removeprefix("bv")
        if name.startswith("bv") and kind in BINARY:
            return lambda left, right: self.binary(kind, left, right)
        if name.startswith("bv") and kind in UNARY:
            return lambda node: self.unary(kind, node)
        raise AttributeError(name)


class ObservedContext(_base.ObservedContext):
    def getAstContext(self):
        if self.ast is None:
            self.capture.emit({"op": "context", "key": "c0"})
            self.ast = ObservedAst(self, self.native.getAstContext())
        return self.ast


def collect():
    assert "Z3" not in dir(_base.triton.SOLVER)
    assert "BITWUZLA" not in dir(_base.triton.SOLVER)
    module, provenance = _base.selected_module(
        "test_ast_eval.py", "TestAstEval", (*CAPTURED, *NATIVE_ONLY),
        ("check_ast",),
    )
    assert not hasattr(module.TestAstEval, "test_urem"), (
        "The original now has a UREM test; extend this characterization."
    )
    inputs, methods, operation_counts = [], [], Counter()
    for method in CAPTURED:
        runs = []
        for _ in range(2):
            capture = _base.Capture()
            module.TritonContext = lambda capture=capture: ObservedContext(capture)
            _base.run_selected(module, "TestAstEval", method)
            assert len(capture.ops) <= 1000, (method, len(capture.ops))
            request, projection = capture.verify()
            runs.append((request, projection, capture))
        assert runs[0][:2] == runs[1][:2], (method, "native runs disagree")
        name = f"original-TestAstEval-{method}"
        inputs.append({"name": name, "request": runs[0][0]})
        operation_counts.update(runs[0][2].counts)
        methods.append({
            "name": name, "native_test_runs": 2,
            "operations": len(runs[0][0]["ops"]),
            "independent_native_query_checks_per_run": len(runs[0][1]),
            "request_sha256": _base.digest(
                json.dumps(runs[0][0], sort_keys=True).encode("utf-8")),
            "query_projection_sha256": _base.digest(
                json.dumps(runs[0][1], sort_keys=True).encode("utf-8")),
        })

    module.TritonContext = _base.triton.TritonContext
    for method in NATIVE_ONLY:
        for _ in range(2):
            _base.run_selected(module, "TestAstEval", method)

    report = {
        "native_python_module": str(Path(_base.triton.__file__).resolve()),
        "native_python_sha256": _base.digest(
            Path(_base.triton.__file__).read_bytes()),
        "retained_capture_sha256": _base.digest(_base_path.read_bytes()),
        "sources": [provenance],
        "captured_test_methods": len(methods),
        "captured_native_test_runs": 2 * len(methods),
        "captured_scenarios": len(inputs),
        "captured_operations": sum(row["operations"] for row in methods),
        "captured_operation_counts": dict(sorted(operation_counts.items())),
        "independent_native_query_checks": sum(
            2 * row["independent_native_query_checks_per_run"] for row in methods),
        "methods": methods,
        "native_only_methods": list(NATIVE_ONLY),
        "native_only_test_runs": 2 * len(NATIVE_ONLY),
        "native_only_reason": (
            "These four unchanged methods create SX/ZX nodes, outside the "
            "scalar width-preserving operator unit. They run through the real "
            "native Python API without capture; their calls are not Rust "
            "differential cases. No method body is filtered or edited."
        ),
        "missing_original_test_methods": ["test_urem"],
        "scope": (
            "Twelve unchanged original test methods and check_ast are captured "
            "twice. Only ARCH.X86_64 fixture text becomes ARCH.AARCH64. Proxies "
            "invoke native Python APIs and retain handles; scalar properties, "
            "hashes, complete rendering and parent counts are checked against "
            "the independent C++ adapter. Raw parent order is not compared."
        ),
        "solver_limitation": (
            "The pinned oracle disables Z3 and Bitwuzla, so check_ast executes "
            "evaluate() but its solver assertion branches do not run. Original "
            "test success is native characterization, not solver-verified "
            "arithmetic. This report does not claim a Rust gate or diff."
        ),
    }
    return {"inputs": inputs, "report": report}


if __name__ == "__main__":
    print(json.dumps(collect()["report"], indent=2, ensure_ascii=False))
