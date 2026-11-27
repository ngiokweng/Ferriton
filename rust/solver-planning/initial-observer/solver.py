"""Observe the complete pinned Solver module using separately enabled native libraries."""

from functools import cache
import json
import os
from pathlib import Path
import subprocess
import sys


@cache
def _native():
    """Load the enabled reference and retain its explicit DLL search directories."""
    root = Path(__file__).resolve().parents[2]
    build = root / "target/solver-native"
    folders = [build / "triton-z3/src/libtriton/Release", build / "z3-4.13.3-x64-win/bin",
               build / "bitwuzla-shared", root / "rust/oracle-native"]
    handles = [os.add_dll_directory(str(p)) for p in folders]
    sys.path.insert(0, str(folders[0]))
    import triton
    if Path(triton.__file__).resolve().parent != folders[0].resolve():
        raise RuntimeError("Solver recording requires its separately enabled native oracle")
    return triton, handles


def scenario(request: str) -> str:
    """Return exact semantic observations; actual solve durations are measured separately."""
    try:
        arg = json.loads(request)
        if not isinstance(arg, dict) or set(arg) != {"backend", "op", "arch", "width", "expr", "limit", "timeout", "memory", "values"}:
            return '"invalid request"'
        if any(type(arg[k]) is not int or not 0 <= arg[k] <= 2**32-1 for k in ("arch", "width", "limit", "timeout", "memory")):
            return '"invalid request"'
        if arg["arch"] not in (0, 1, 2) or not 1 <= arg["width"] <= 512 or arg["limit"] > 32:
            return '"invalid request"'
        if arg["backend"] not in ("z3", "bitwuzla") or arg["op"] not in ("sat", "model", "models", "evaluate", "simplify", "lifecycle", "selection"):
            return '"invalid request"'
        if not isinstance(arg["values"], list) or len(arg["values"]) != 3 or any(type(v) is not str or not v.isascii() or not v.isdigit() or len(v) > 155 for v in arg["values"]):
            return '"invalid request"'
    except (ValueError, TypeError, RecursionError):
        return '"invalid request"'
    t, _ = _native()
    ctx = t.TritonContext() if arg["arch"] == 0 else t.TritonContext(t.ARCH.AARCH64 if arg["arch"] == 1 else t.ARCH.ARM32)
    ast, variables, retained = ctx.getAstContext(), {}, []

    def build(spec):
        """Construct a finite native AST directly from shared input data."""
        if not isinstance(spec, list) or not spec or type(spec[0]) is not str:
            raise ValueError("invalid expression")
        op, args = spec[0], spec[1:]
        if op == "var":
            index = args[0]
            if type(index) is not int or not 0 <= index < 3: raise ValueError("invalid variable")
            if index not in variables:
                variable = ctx.newSymbolicVariable(arg["width"], "input" + str(index))
                node = ast.variable(variable)
                ctx.setConcreteVariableValue(variable, int(arg["values"][index]))
                variables[index] = (variable, node)
            return variables[index][1]
        if op == "bv": return ast.bv(int(args[0]), args[1])
        if op == "integer": return ast.integer(int(args[0]))
        if op == "string": return ast.string(args[0])
        if op == "array": return ast.array(args[0])
        if op == "null": return None
        if op == "reference":
            expression = ctx.newSymbolicExpression(build(args[0]), "solver reference")
            retained.append(expression)
            return ast.reference(expression)
        if op == "let": return ast.let(args[0], build(args[1]), build(args[2]))
        if op == "forall": return ast.forall([build(s) for s in args[:-1]], build(args[-1]))
        if op in ("extract",): return ast.extract(args[0], args[1], build(args[2]))
        if op in ("sx", "zx"): return getattr(ast, op)(args[0], build(args[1]))
        if op in ("bvrol", "bvror"): return getattr(ast, op)(build(args[0]), args[1])
        if op in ("land", "lor", "concat"): return getattr(ast, op)([build(s) for s in args])
        if op in ("eq", "distinct"): return getattr(ast, "equal" if op == "eq" else op)(build(args[0]), build(args[1]))
        if op in ("assert",): return ast.assert_(build(args[0]))
        return getattr(ast, op)(*[build(s) for s in args])

    def models(items):
        """Observe maps by variable ID while retaining the native model-vector order."""
        return [[[key, str(value.getValue()), value.getSize(), str(value), str(value.getVariable())]
                 for key, value in sorted(model.items())] for model in items]

    try:
        ctx.setSolver(getattr(t.SOLVER, arg["backend"].upper()))
        ctx.setSolverTimeout(arg["timeout"])
        ctx.setSolverMemoryLimit(arg["memory"])
        if arg["op"] == "selection":
            before = ctx.getSolver()
            errors = []
            for kind in (0, 1, 99):
                try: ctx.setSolver(kind)
                except Exception as error: errors.append(str(error))
            result = [before, ctx.getSolver(), errors]
        elif arg["op"] == "lifecycle":
            before = ctx.getSolver()
            ctx.reset()
            result = [before, ctx.getSolver()]
        else:
            node = build(arg["expr"])
            if arg["op"] == "evaluate": result = str(ctx.evaluateAstViaSolver(node))
            elif arg["op"] == "simplify":
                node = ctx.simplify(node, True)
                result = [str(node), str(node.evaluate()), node.getBitvectorSize(), node.isSymbolized(), node.isLogical(), node.getType()]
            elif arg["op"] == "sat":
                value, status, duration = ctx.isSat(node, status=True, timeout=0)
                result = [value, status]
            else:
                if arg["op"] == "model":
                    value, status, duration = ctx.getModel(node, status=True, timeout=0)
                    value = [value]
                else:
                    value, status, duration = ctx.getModels(node, arg["limit"], status=True, timeout=0)
                result = [models(value), status]
        return json.dumps(result, ensure_ascii=False, separators=(",", ":"))
    except Exception as error:
        return json.dumps({"error": str(error)}, ensure_ascii=False, separators=(",", ":"))
