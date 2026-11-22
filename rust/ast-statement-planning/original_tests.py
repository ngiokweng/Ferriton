"""Capture whole unchanged non-array representation/duplication test methods."""
from collections import Counter
import importlib.util
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
spec = importlib.util.spec_from_file_location("_private_statement_capture", HERE.parent / "ast-predicate-planning/original_tests.py")
retained = importlib.util.module_from_spec(spec)
spec.loader.exec_module(retained)
base = retained.base
sys.path.insert(0, str(REPO / "rust/reference"))
from ast_statement import scenario
base.scenario = scenario


class ObservedNode(base.ObservedNode):
    def binary(self, kind, other):
        if isinstance(other, int):
            other = self.context.bv(other, self.native.getBitvectorSize())
        return self.context.binary(kind, self, other)

    def __eq__(self, other):
        return self.binary("equal", other)

    def __ne__(self, other):
        return self.context.lnot(self.binary("equal", other))

    def getHash(self):
        self.observe()
        return self.native.getHash()


for name, kind in (("and", "and"), ("add", "add"), ("sub", "sub"), ("xor", "xor"),
                   ("or", "or"), ("mul", "mul"), ("truediv", "udiv"), ("floordiv", "udiv"),
                   ("mod", "urem"), ("lshift", "shl"), ("rshift", "lshr"),
                   ("le", "ule"), ("ge", "uge"), ("lt", "ult"), ("gt", "ugt")):
    setattr(ObservedNode, "__"+name+"__", lambda self, other, kind=kind: self.binary(kind, other))
for name, kind in (("invert", "not"), ("neg", "neg")):
    setattr(ObservedNode, "__"+name+"__", lambda self, kind=kind: self.context.unary(kind, self))
base.ObservedNode = ObservedNode


class ObservedAst(retained.ObservedAst):
    def lnot(self, node):
        return self.capture.wrap(self.native.lnot(node.native), self,
                                 {"op": "node", "ctx": "c0", "kind": "lnot", "node": node.key})

    def string(self, text):
        return self.capture.wrap(self.native.string(text), self,
                                 {"op": "node", "ctx": "c0", "kind": "string", "value": text})

    def assert_(self, node):
        return self.capture.wrap(self.native.assert_(node.native), self,
                                 {"op": "node", "ctx": "c0", "kind": "assert", "node": node.key})

    def declare(self, node):
        return self.capture.wrap(self.native.declare(node.native), self,
                                 {"op": "node", "ctx": "c0", "kind": "declare", "node": node.key})

    def compound(self, nodes):
        return self.capture.wrap(self.native.compound([n.native for n in nodes]), self,
                                 {"op": "node", "ctx": "c0", "kind": "compound", "children": [n.key for n in nodes]})

    def forall(self, nodes, body):
        return self.capture.wrap(self.native.forall([n.native for n in nodes], body.native), self,
                                 {"op": "node", "ctx": "c0", "kind": "forall", "children": [n.key for n in nodes], "body": body.key})

    def let(self, alias, bound, body):
        return self.capture.wrap(self.native.let(alias, bound.native, body.native), self,
                                 {"op": "node", "ctx": "c0", "kind": "let", "alias": alias, "bound": bound.key, "body": body.key})

    def duplicate(self, node):
        # pyAstContext.cpp:1185 passes true to newInstance: Python's duplicate
        # is the native unrolling copy, unlike the seam's normal duplicate.
        return self.capture.wrap(self.native.duplicate(node.native), self,
                                 {"op": "unroll", "node": node.key})


class ObservedContext(retained.ObservedContext):
    def __init__(self, capture, architecture=None):
        super().__init__(capture)
        if architecture is not None:
            self.setArchitecture(architecture)

    def getAstContext(self):
        if self.ast is None:
            self.capture.emit({"op": "context", "key": "c0"})
            self.ast = ObservedAst(self, self.native.getAstContext())
        return self.ast

    def setAstRepresentationMode(self, mode):
        self.native.setAstRepresentationMode(mode)
        self.capture.emit({"op": "representation", "ctx": "c0", "id": mode})

    def getAstRepresentationMode(self):
        return self.native.getAstRepresentationMode()


def collect():
    selections = (
        ("test_ast_representation.py", "TestAstRepresentation", ("test_smt_representation", "test_python_representation")),
        ("test_ast_duplication.py", "TestAstDuplication", ("test_duplication",)),
    )
    inputs, methods, sources, counts = [], [], [], Counter()
    for filename, classname, names in selections:
        module, provenance = retained.retained.selected(filename, classname, names)
        sources.append(provenance)
        for name in names:
            runs = []
            for _ in range(2):
                capture = base.Capture()
                module.TritonContext = lambda *args, capture=capture: ObservedContext(capture, *args)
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
              "scope": "Complete unchanged SMT/Python representation and duplication methods; only architecture fixtures change. Calls invoke native Python; every captured query is checked against C++.",
              "excluded": "Solver conversion and lifting methods need unapproved solver/IR capabilities; no solver or Pcode original test method is claimed."}
    return {"inputs": inputs, "report": report}


if __name__ == "__main__":
    print(json.dumps(collect()["report"], indent=2))
