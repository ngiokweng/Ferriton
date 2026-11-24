"""Capture numeric calls made by the original AST evaluation tests.

The C++ class cannot be instrumented by rust-anything's Python function wrapper.
This proxy observes real native calls without changing the original test source.
"""
from collections import Counter
import importlib.util
import json
from pathlib import Path
import sys
import unittest

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "reference"))
from numeric import scenario, _unary, _binary

SOURCE = HERE.parents[1].parent / "Triton/src/testers/unittests/test_ast_eval.py"
spec = importlib.util.spec_from_file_location("original_ast_eval", SOURCE)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)
rows, counts = [], Counter()


class ObservedAst:
    def __init__(self, native):
        self.native = native

    def __getattr__(self, name):
        method = getattr(self.native, name)
        if name not in _unary + _binary:
            return method

        def call(*args):
            result = method(*args)
            if name == "bv":
                # Expose Python signed inputs as their native uint512 bit pattern.
                op = {"op": name, "a": str(int(args[0]) % (1 << 512)), "width": args[1]}
            else:
                op = {"op": name, "a": str(args[0].evaluate()), "width": args[0].getBitvectorSize()}
                if name in _binary:
                    op.update(b=str(args[1].evaluate()), right_width=args[1].getBitvectorSize())
            request = json.dumps({"ops": [op]}, separators=(",", ":"))
            expected = [{"value": str(result.evaluate()), "width": result.getBitvectorSize()}]
            assert json.loads(scenario(request)) == expected, (name, op)
            rows.append({"fn": "scenario", "args": [request]})
            counts[name] += 1
            return result
        return call


class CapturedTests(module.TestAstEval):
    def setUp(self):
        # Oracle Capstone contains ARM only; numeric test bodies are unchanged.
        self.ctx = module.TritonContext(module.ARCH.AARCH64)
        self.astCtxt = ObservedAst(self.ctx.getAstContext())


names = ("sub", "add", "xor", "or", "and", "nand", "nor", "xnor", "mul",
         "neg", "not", "sdiv", "udiv", "ashr", "lshr", "shl", "smod", "srem")
suite = unittest.TestSuite(CapturedTests("test_" + name) for name in names)
result = unittest.TextTestRunner(verbosity=1).run(suite)
assert result.wasSuccessful()
(HERE / "original-test-inputs.jsonl").write_text("".join(json.dumps(row) + "\n" for row in rows), encoding="utf-8")
report = {"source": str(SOURCE), "tests_run": result.testsRun, "captured_calls": len(rows),
          "operations": dict(counts), "native_results_checked_against_adapter": True,
          "scope": "Original numeric test bodies with AArch64 fixture; solver queries disabled in the pinned oracle."}
(HERE / "original-test-capture.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
print(json.dumps(report, indent=2))
