"""Capture unchanged original methods using the native Python API and C++ seam."""
from collections import Counter
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
spec = importlib.util.spec_from_file_location("_private_predicate_capture", HERE.parent / "ast-transform-planning/original_tests.py")
retained = importlib.util.module_from_spec(spec)
spec.loader.exec_module(retained)
base = retained.base
sys.path.insert(0, str(REPO / "rust/reference"))
from ast_predicate import scenario
base.scenario = scenario


class ObservedNode(base.ObservedNode):
    def __eq__(self, other):
        return self.context.binary("equal", self, other)


base.ObservedNode = ObservedNode


class ObservedAst(retained.ObservedAst):
    def binary(self, kind, left, right, native=None):
        if kind not in ("equal", "distinct", "iff", "sge", "sgt", "sle", "slt", "uge", "ugt", "ule", "ult"):
            return super().binary(kind, left, right, native)
        method = "bv"+kind if kind in ("sge", "sgt", "sle", "slt", "uge", "ugt", "ule", "ult") else kind
        if native is None:
            native = getattr(self.native, method)(left.native, right.native)
        return self.capture.wrap(native, self, {"op": "node", "ctx": "c0", "kind": kind, "left": left.key, "right": right.key})

    def __getattr__(self, name):
        kind = name.removeprefix("bv")
        if kind in ("equal", "distinct", "iff", "sge", "sgt", "sle", "slt", "uge", "ugt", "ule", "ult"):
            return lambda left, right: self.binary(kind, left, right)
        return super().__getattr__(name)

    def bvtrue(self):
        return self.bv(1, 1)

    def bvfalse(self):
        return self.bv(0, 1)

    def logical(self, kind, nodes):
        native = getattr(self.native, kind)([node.native for node in nodes])
        return self.capture.wrap(native, self, {"op": "node", "ctx": "c0", "kind": kind, "children": [node.key for node in nodes]})

    def land(self, nodes):
        return self.logical("land", nodes)

    def lor(self, nodes):
        return self.logical("lor", nodes)

    def lxor(self, nodes):
        return self.logical("lxor", nodes)

    def ite(self, condition, then, otherwise):
        native = self.native.ite(condition.native, then.native, otherwise.native)
        return self.capture.wrap(native, self, {"op": "node", "ctx": "c0", "kind": "ite", "if": condition.key, "then": then.key, "else": otherwise.key})


class ObservedContext(retained.ObservedContext):
    def getAstContext(self):
        if self.ast is None:
            self.capture.emit({"op": "context", "key": "c0"})
            self.ast = ObservedAst(self, self.native.getAstContext())
        return self.ast


def collect():
    selections = (
        ("test_ast_eval.py", "TestAstEval", ("test_iff", "test_logical"), ("check_ast",)),
        ("test_ast_simplification.py", "TestAstSimplification5", ("test_ite",), ()),
    )
    inputs, methods, sources, counts = [], [], [], Counter()
    for filename, classname, names, helpers in selections:
        module, provenance = retained.selected(filename, classname, names, helpers)
        sources.append(provenance)
        for name in names:
            runs = []
            for _ in range(2):
                capture = base.Capture()
                module.TritonContext = lambda capture=capture: ObservedContext(capture)
                base.run_selected(module, classname, name)
                assert len(capture.ops) <= 1000
                request, projection = capture.verify()
                runs.append((request, projection, capture))
            assert runs[0][:2] == runs[1][:2], (classname, name)
            label = f"original-{classname}-{name}"
            inputs.append({"name": label, "area": "original-tests", "request": runs[0][0]})
            counts.update(runs[0][2].counts)
            methods.append({"name": label, "runs": 2, "operations": len(runs[0][0]["ops"]), "native_query_checks_per_run": len(runs[0][1])})
    report = {"sources": sources, "methods": methods, "captured_test_methods": len(methods), "captured_test_runs": 2*len(methods),
              "captured_operations_per_run": sum(m["operations"] for m in methods),
              "independent_native_query_checks": sum(2*m["native_query_checks_per_run"] for m in methods),
              "operation_counts": dict(sorted(counts.items())),
              "solver_limitation": "Pinned build has no Z3/Bitwuzla; solver assertions do not run.",
              "excluded_original_tests": "Whole representation fixtures include deferred kinds; instruction execution/callback/solver tests are outside this checkpoint."}
    return {"inputs": inputs, "report": report}


if __name__ == "__main__":
    print(json.dumps(collect()["report"], indent=2))
