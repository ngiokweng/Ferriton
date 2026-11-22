"""Capture unchanged selected original tests through the real native Python API.

Only ARCH.X86_64 fixtures become ARCH.AARCH64. The proxies observe real calls,
retain their graph handles for the scenario, and compare scalar/query results
with the independent C++ seam. They do not supply expected graph algorithms.
Run directly to validate; collect() returns inputs/report without writing files.
"""
import ast
from collections import Counter
import hashlib
import json
from pathlib import Path
import sys
import types
import unittest

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
ORIGINAL = REPO.parent / "Triton"
SOURCES = ORIGINAL / "src/testers/unittests"
NATIVE = REPO / "rust/oracle-native"
sys.path.insert(0, str(NATIVE))
import triton

assert Path(triton.__file__).resolve().parent == NATIVE.resolve()
assert hashlib.sha256(Path(triton.__file__).read_bytes()).hexdigest() == (
    "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
)
sys.path.insert(0, str(REPO / "rust/reference"))
from ast_foundation import scenario


def digest(data):
    return hashlib.sha256(data).hexdigest()


def selected_module(filename, classname, methods, helpers=()):
    source_path = SOURCES / filename
    raw = source_path.read_bytes()
    source = raw.decode("utf-8")
    transformed = source.replace("ARCH.X86_64", "ARCH.AARCH64")
    assert source.count("ARCH.X86_64") == 1, filename
    assert transformed.replace("ARCH.AARCH64", "ARCH.X86_64") == source
    trees = [ast.parse(text) for text in (source, transformed)]
    bodies = []
    for tree, text in zip(trees, (source, transformed)):
        cls = next(node for node in tree.body if isinstance(node, ast.ClassDef)
                   and node.name == classname)
        bodies.append({node.name: ast.get_source_segment(text, node)
                       for node in cls.body if isinstance(node, ast.FunctionDef)})
    retained = {}
    for name in (*methods, *helpers):
        assert bodies[0][name] == bodies[1][name], (filename, name)
        retained[name] = digest(bodies[0][name].encode("utf-8"))
    module = types.ModuleType("captured_original_" + filename.removesuffix(".py"))
    exec(compile(transformed, str(source_path), "exec"), module.__dict__)
    return module, {
        "source": source_path.relative_to(ORIGINAL).as_posix(),
        "source_sha256": digest(raw),
        "transformed_source_sha256": digest(transformed.encode("utf-8")),
        "fixture_transformation": "ARCH.X86_64 -> ARCH.AARCH64",
        "fixture_replacements": 1,
        "unchanged_method_source_sha256": retained,
        "methods": list(methods),
        "helpers": list(helpers),
    }


class Capture:
    def __init__(self):
        self.ops = []
        self.queries = []
        self.handles = []
        self.counts = Counter()
        self.next_id = Counter()

    def key(self, prefix):
        key = prefix + str(self.next_id[prefix])
        self.next_id[prefix] += 1
        return key

    def emit(self, op):
        self.ops.append(op)
        self.counts[op["op"]] += 1
        return len(self.ops) - 1

    def query(self, op, expected):
        self.queries.append((self.emit(op), expected))

    def wrap(self, native, context, op):
        key = self.key("n")
        self.emit(dict(op, key=key))
        node = ObservedNode(self, native, context, key)
        self.handles.append(node)
        node.observe()
        return node

    def verify(self):
        request = {"ops": self.ops}
        actual = json.loads(scenario(json.dumps(request, ensure_ascii=False)))
        assert isinstance(actual, list) and len(actual) == len(self.ops), actual
        assert all("error" not in row for row in actual), actual
        projection = []
        for index, expected in self.queries:
            result = actual[index]["result"]
            if isinstance(expected, dict):
                got = {key: result[key] for key in expected}
            else:
                got = result
            assert got == expected, {"op": self.ops[index], "expected": expected, "actual": got}
            projection.append(got)
        return request, projection


class ObservedNode:
    def __init__(self, capture, native, context, key):
        self.capture, self.native, self.context, self.key = capture, native, context, key

    def observe(self):
        n = self.native
        expected = {
            "type": n.getType(), "width": n.getBitvectorSize(),
            "value": hex(n.evaluate()), "hash": hex(n.getHash()), "depth": n.getLevel(),
            "symbolized": n.isSymbolized(), "logical": n.isLogical(), "array": n.isArray(),
            "text": str(n), "parent_count": len(n.getParents()), "context": "c0",
        }
        if n.getBitvectorSize():
            expected.update(signed=n.isSigned(), mask=hex(n.getBitvectorMask()))
        self.capture.query({"op": "node_state", "node": self.key, "render": True}, expected)

    def evaluate(self):
        self.observe()
        return self.native.evaluate()

    def __str__(self):
        self.observe()
        return str(self.native)

    def __add__(self, other):
        if isinstance(other, int):
            other = self.context.bv(other, self.native.getBitvectorSize())
        assert isinstance(other, ObservedNode)
        native = self.native + other.native
        return self.context.binary("add", self, other, native)


class ObservedVariable:
    def __init__(self, native, key):
        self.native, self.key = native, key


class ObservedExpression:
    def __init__(self, context, native, key, root):
        self.context, self.native, self.key, self.root = context, native, key, root

    def getAst(self):
        return self.context.capture.wrap(
            self.native.getAst(), self.context.ast,
            {"op": "alias", "node": self.root.key},
        )


class ObservedAst:
    def __init__(self, context, native):
        self.context, self.native, self.capture = context, native, context.capture

    def bv(self, value, size):
        native = self.native.bv(value, size)
        return self.capture.wrap(native, self, {
            "op": "node", "ctx": "c0", "kind": "bv", "size": size,
            "value": hex(value % (1 << 512)),
        })

    def variable(self, variable):
        native = self.native.variable(variable.native)
        return self.capture.wrap(native, self, {
            "op": "node", "ctx": "c0", "kind": "variable", "var": variable.key,
        })

    def reference(self, expression):
        native = self.native.reference(expression.native)
        return self.capture.wrap(native, self, {
            "op": "node", "ctx": "c0", "kind": "reference", "expr": expression.key,
        })

    def binary(self, kind, left, right, native=None):
        if native is None:
            method = self.native.bvadd if kind == "add" else self.native.bvxor
            native = method(left.native, right.native)
        return self.capture.wrap(native, self, {
            "op": "node", "ctx": "c0", "kind": kind,
            "left": left.key, "right": right.key,
        })

    def bvadd(self, left, right):
        return self.binary("add", left, right)

    def bvxor(self, left, right):
        return self.binary("xor", left, right)

    def unroll(self, node):
        return self.capture.wrap(self.native.unroll(node.native), self,
                                 {"op": "unroll", "node": node.key})

    def dereference(self, node):
        return self.capture.wrap(self.native.dereference(node.native), self,
                                 {"op": "dereference", "node": node.key})


class ObservedContext:
    def __init__(self, capture):
        self.capture = capture
        self.native = triton.TritonContext()
        self.ast = None
        self.expressions = {}

    def setArchitecture(self, architecture):
        assert architecture == triton.ARCH.AARCH64
        self.native.setArchitecture(architecture)

    def getAstContext(self):
        if self.ast is None:
            self.capture.emit({"op": "context", "key": "c0"})
            self.ast = ObservedAst(self, self.native.getAstContext())
        return self.ast

    def newSymbolicVariable(self, size):
        native = self.native.newSymbolicVariable(size)
        key = self.capture.key("v")
        self.capture.emit({
            "op": "variable", "key": key, "id": native.getId(), "size": native.getBitSize(),
            "type": native.getType(), "origin": native.getOrigin(),
            "alias": native.getAlias(), "comment": native.getComment(),
        })
        result = ObservedVariable(native, key)
        self.capture.handles.append(result)
        return result

    def newSymbolicExpression(self, node, comment):
        native = self.native.newSymbolicExpression(node.native, comment)
        key = self.capture.key("e")
        self.capture.emit({
            "op": "expression", "key": key, "node": node.key, "id": native.getId(),
            "type": native.getType(), "comment": native.getComment(),
        })
        result = ObservedExpression(self, native, key, node)
        self.expressions[native.getId()] = result
        self.capture.handles.append(result)
        return result

    def getSymbolicExpression(self, ident):
        # Call the real getter too; the proxy is an observation handle for it.
        native = self.native.getSymbolicExpression(ident)
        result = self.expressions[ident]
        assert native.getId() == result.native.getId()
        return result


def run_selected(module, classname, method):
    result = unittest.TestResult()
    getattr(module, classname)(method).run(result)
    assert result.testsRun == 1 and result.wasSuccessful(), {
        "method": method, "errors": result.errors, "failures": result.failures,
    }


def collect():
    assert "Z3" not in dir(triton.SOLVER) and "BITWUZLA" not in dir(triton.SOLVER), (
        "This capture reports a solver-disabled oracle; update its scope for a different build."
    )
    selections = [
        ("test_ast_reference.py", "TestAstReference", (
            "test_ssa_ref", "test_unroll_ssa_ref", "test_unroll_ssa_deep_ref"), ()),
        ("test_ast_utils.py", "TestAstUtils", ("test_dereference",), ()),
        ("test_ast_eval.py", "TestAstEval", ("test_add", "test_xor"), ("check_ast",)),
    ]
    inputs, provenance, methods_report, operation_counts = [], [], [], Counter()
    for filename, classname, methods, helpers in selections:
        module, source_report = selected_module(filename, classname, methods, helpers)
        provenance.append(source_report)
        for method in methods:
            runs = []
            for _ in range(2):
                capture = Capture()
                module.TritonContext = lambda capture=capture: ObservedContext(capture)
                run_selected(module, classname, method)
                request, projection = capture.verify()
                runs.append((request, projection, capture))
            assert runs[0][:2] == runs[1][:2], (filename, method, "nondeterministic capture")
            name = f"original-{classname}-{method}"
            inputs.append({"name": name, "request": runs[0][0]})
            operation_counts.update(runs[0][2].counts)
            methods_report.append({
                "name": name, "native_test_runs": 2, "operations": len(runs[0][0]["ops"]),
                "independent_native_query_checks_per_run": len(runs[0][1]),
                "request_sha256": digest(json.dumps(runs[0][0], sort_keys=True).encode()),
                "query_projection_sha256": digest(json.dumps(runs[0][1], sort_keys=True).encode()),
            })
    memory_methods = (
        "test_address", "test_bit_size", "test_size", "test_type", "test_scale",
        "test_displacement", "test_ast_gen", "test_overlaping",
    )
    module, memory_source = selected_module(
        "test_memory.py", "TestMemory", memory_methods,
    )
    for method in memory_methods:
        for _ in range(2):
            run_selected(module, "TestMemory", method)
    provenance.append(memory_source)
    report = {
        "native_python_module": str(Path(triton.__file__).resolve()),
        "native_python_sha256": digest(Path(triton.__file__).read_bytes()),
        "sources": provenance,
        "captured_test_methods": len(methods_report),
        "captured_native_test_runs": 2 * len(methods_report),
        "captured_scenarios": len(inputs),
        "captured_operations": sum(row["operations"] for row in methods_report),
        "captured_operation_counts": dict(sorted(operation_counts.items())),
        "independent_native_query_checks": sum(
            2 * row["independent_native_query_checks_per_run"] for row in methods_report
        ),
        "methods": methods_report,
        "memory_original_methods_without_capture": list(memory_methods),
        "memory_original_native_test_runs": 2 * len(memory_methods),
        "scope": (
            "Selected original test methods and helper bodies are unchanged; only the exact "
            "X86_64 fixture token becomes AARCH64. Proxies invoke the native Python APIs and "
            "retain handles for reproducible labelled scenarios. Scalar graph properties, "
            "structural hashes, rendering and parent counts are checked independently against "
            "the native C++ adapter at each observed query. Raw parent order is not compared."
        ),
        "solver_limitation": (
            "The original check_ast helper executes native evaluate() for all 30 add/xor "
            "cases, but its Z3/Bitwuzla assertion branches do not run because the pinned "
            "oracle has no solver backends. Captured native evaluation is characterization, "
            "not solver-verified arithmetic."
        ),
        "memory_scope": (
            "Eight architecture-independent original MemoryAccess methods run against the "
            "real Python API without proxy capture. X86 register-name and engine LEA "
            "generation methods are excluded; this is not whole-test-file coverage."
        ),
    }
    return {"inputs": inputs, "report": report}


if __name__ == "__main__":
    print(json.dumps(collect()["report"], indent=2, ensure_ascii=False))
