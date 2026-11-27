"""Observe pinned Synthesis outputs and shared state through one module-level transport."""

from functools import cache
import json
import os
from pathlib import Path
import sys


@cache
def _native():
    """Return the both-enabled oracle and retained Windows DLL directory handles."""
    root = Path(__file__).resolve().parents[2]
    folders = [root / "target/solver-native/triton-z3/src/libtriton/Release",
               root / "target/solver-native/z3-4.13.3-x64-win/bin",
               root / "target/solver-native/bitwuzla-shared", root / "rust/oracle-native"]
    handles = [os.add_dll_directory(str(path)) for path in folders]
    sys.path.insert(0, str(folders[0]))
    import triton
    if Path(triton.__file__).resolve().parent != folders[0].resolve():
        raise RuntimeError("Synthesis requires its separately enabled pinned oracle")
    return triton, handles


def scenario(request: str) -> str:
    """Return exact native graph/state/error observations for a bounded JSON scenario."""
    try:
        arg = json.loads(request)
        if not isinstance(arg, dict) or set(arg) != {"arch", "expr", "flags", "representation", "values", "updates", "optimize", "solver"}:
            return '"invalid request"'
        if type(arg["arch"]) is not int or arg["arch"] not in (0, 1, 2, 3):
            return '"invalid request"'
        if type(arg["representation"]) is not int or arg["representation"] not in (0, 1, 2):
            return '"invalid request"'
        if not isinstance(arg["flags"], list) or len(arg["flags"]) != 3 or any(type(v) is not bool for v in arg["flags"]):
            return '"invalid request"'
        if type(arg["optimize"]) is not bool or arg["solver"] not in ("default", "bitwuzla"):
            return '"invalid request"'
        if not isinstance(arg["values"], list) or len(arg["values"]) != 8 or any(type(v) is not str or not v.isascii() or not v.isdigit() or len(v) > 155 for v in arg["values"]):
            return '"invalid request"'
        if not isinstance(arg["updates"], list) or len(arg["updates"]) > 8 or any(type(v) is not int or not 0 <= v <= 255 for v in arg["updates"]):
            return '"invalid request"'
    except (ValueError, TypeError, RecursionError):
        return '"invalid request"'
    t, _ = _native()
    ctx = t.TritonContext() if arg["arch"] == 0 else t.TritonContext(t.ARCH.AARCH64 if arg["arch"] == 1 else t.ARCH.ARM32)
    ast, variables, shared, retained = ctx.getAstContext(), {}, {}, []
    if arg["arch"] == 3:
        ctx.setThumb(True)
    ctx.setAstRepresentationMode(arg["representation"])
    ctx.setMode(t.MODE.AST_OPTIMIZATIONS, arg["optimize"])
    if arg["solver"] == "bitwuzla" and arg["arch"]:
        ctx.setSolver(t.SOLVER.BITWUZLA)

    def build(spec):
        """Build real native nodes, retaining shared expression owners until observation ends."""
        op, args = spec[0], spec[1:]
        if op == "var":
            index, width, alias = args
            if index not in variables:
                variable = ctx.newSymbolicVariable(width, alias)
                node = ast.variable(variable)
                ctx.setConcreteVariableValue(variable, int(arg["values"][index]) & ((1 << width) - 1))
                variables[index] = (variable, node)
            return variables[index][1]
        if op == "bv":
            return ast.bv(int(args[0]), args[1])
        if op == "integer":
            return ast.integer(int(args[0]))
        if op == "string":
            return ast.string(args[0])
        if op == "ref":
            expression = ctx.newSymbolicExpression(build(args[0]), "synthesis reference")
            retained.append(expression)
            return ast.reference(expression)
        if op == "shared":
            if args[0] not in shared:
                shared[args[0]] = build(args[1])
            return shared[args[0]]
        if op == "zx" or op == "sx":
            return getattr(ast, op)(args[0], build(args[1]))
        if op == "extract":
            return ast.extract(args[0], args[1], build(args[2]))
        return getattr(ast, op)(*[build(child) for child in args])

    def snapshot(node):
        """Observe real graph caches and variable IDs without address-dependent values."""
        if node is None:
            return None
        return {"text": str(node), "value": str(node.evaluate()), "hash": str(node.getHash()),
                "level": node.getLevel(), "width": node.getBitvectorSize(), "type": node.getType(),
                "symbolized": node.isSymbolized(),
                "variable_ids": [v.getSymbolicVariable().getId() for v in ast.search(node, t.AST_NODE.VARIABLE)]}

    try:
        node = build(arg["expr"])
        before = snapshot(node)
        output = ctx.synthesize(node, constant=arg["flags"][0], subexpr=arg["flags"][1], opaque=arg["flags"][2])
        result = {"input_before": before, "input_after": snapshot(node), "output": snapshot(output),
                  "values_after": [str(ctx.getConcreteVariableValue(v[0])) for _, v in sorted(variables.items())],
                  "live_ids": sorted(ctx.getSymbolicVariables())}
        result["next_id"] = ctx.newSymbolicVariable(8).getId()
        result["updated_values"] = []
        for value in arg["updates"]:
            for index, (variable, _) in sorted(variables.items()):
                ctx.setConcreteVariableValue(variable, (value + index) & ((1 << variable.getBitSize()) - 1))
            result["updated_values"].append([str(node.evaluate()), str(output.evaluate()) if output is not None else None])
    except (TypeError, ValueError, AttributeError, IndexError) as error:
        result = {"error": str(error)}
    return json.dumps(result, separators=(",", ":"), ensure_ascii=False)
