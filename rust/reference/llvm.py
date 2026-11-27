"""Observe the complete pinned LLVM module through its independently enabled oracle."""

from functools import cache
import json
import os
from pathlib import Path
import sys


@cache
def _native():
    """Load the LLVM-enabled original and retain its explicit DLL directories."""
    root = Path(__file__).resolve().parents[2]
    folders = [root / "target/llvm-native/triton/src/libtriton/Release",
               root / "target/solver-native/z3-4.13.3-x64-win/bin",
               root / "target/solver-native/bitwuzla-shared", root / "rust/oracle-native"]
    handles = [os.add_dll_directory(str(path)) for path in folders]
    sys.path.insert(0, str(folders[0]))
    import triton
    if Path(triton.__file__).resolve().parent != folders[0].resolve() or not triton.VERSION.LLVM_INTERFACE:
        raise RuntimeError("LLVM requires its separately enabled pinned oracle")
    return triton, handles


def scenario(request: str) -> str:
    """Return exact IR, graph, state and error observations for a JSON scenario."""
    try:
        arg = json.loads(request)
        keys = {"arch", "expr", "op", "optimize", "fname", "representation", "values", "updates"}
        if not isinstance(arg, dict) or set(arg) != keys:
            return '"invalid request"'
        if type(arg["arch"]) is not int or arg["arch"] not in (0, 1, 2, 3):
            return '"invalid request"'
        if type(arg["representation"]) is not int or arg["representation"] not in (0, 1, 2):
            return '"invalid request"'
        if arg["op"] not in ("lift", "expression", "simplify", "dispatch", "lifecycle") or type(arg["optimize"]) is not bool or type(arg["fname"]) is not str:
            return '"invalid request"'
        if not isinstance(arg["values"], list) or len(arg["values"]) != 8 or any(type(v) is not str or not v.isascii() or not v.isdigit() or len(v) > 155 for v in arg["values"]):
            return '"invalid request"'
        if not isinstance(arg["updates"], list) or len(arg["updates"]) > 8 or any(type(v) is not int or not 0 <= v <= 255 for v in arg["updates"]):
            return '"invalid request"'
    except (ValueError, TypeError, RecursionError):
        return '"invalid request"'
    t, _ = _native()
    ctx = t.TritonContext() if arg["arch"] == 0 else t.TritonContext(t.ARCH.AARCH64 if arg["arch"] == 1 else t.ARCH.ARM32)
    if arg["arch"] == 3:
        ctx.setThumb(True)
    ctx.setAstRepresentationMode(arg["representation"])
    ast, variables, shared, retained = ctx.getAstContext(), {}, {}, []

    def build(spec):
        """Construct source nodes while retaining reference and shared-node owners."""
        if not isinstance(spec, list) or not spec or type(spec[0]) is not str:
            raise ValueError("invalid expression")
        op, args = spec[0], spec[1:]
        if op == "var":
            index, width, alias = args
            if type(index) is not int or not 0 <= index < 8:
                raise ValueError("invalid variable")
            if index not in variables:
                variable = ctx.newSymbolicVariable(width, alias)
                node = ast.variable(variable)
                ctx.setConcreteVariableValue(variable, int(arg["values"][index]) & ((1 << width) - 1))
                variables[index] = (variable, node)
            return variables[index][1]
        if op == "bv": return ast.bv(int(args[0]), args[1])
        if op == "string": return ast.string(args[0])
        if op == "array": return ast.array(args[0])
        if op == "shared":
            if args[0] not in shared: shared[args[0]] = build(args[1])
            return shared[args[0]]
        if op == "ref":
            expression = ctx.newSymbolicExpression(build(args[0]), "llvm reference")
            retained.append(expression)
            return ast.reference(expression)
        if op in ("sx", "zx"): return getattr(ast, op)(args[0], build(args[1]))
        if op == "extract": return ast.extract(args[0], args[1], build(args[2]))
        if op in ("bvrol", "bvror"): return getattr(ast, op)(build(args[0]), args[1])
        if op in ("bvrol_node", "bvror_node"): return getattr(ast, op.removesuffix("_node"))(build(args[0]), build(args[1]))
        if op == "let": return ast.let(args[0], build(args[1]), build(args[2]))
        if op == "forall": return ast.forall([build(s) for s in args[:-1]], build(args[-1]))
        if op in ("land", "lor", "lxor", "concat", "compound"): return getattr(ast, op)([build(s) for s in args])
        if op == "assert": return ast.assert_(build(args[0]))
        return getattr(ast, op)(*[build(s) for s in args])

    def snapshot(node):
        """Observe real graph caches and native variable traversal order."""
        return {"text": str(node), "value": str(node.evaluate()), "hash": str(node.getHash()),
                "level": node.getLevel(), "width": node.getBitvectorSize(), "type": node.getType(),
                "symbolized": node.isSymbolized(), "logical": node.isLogical(),
                "variable_ids": [v.getSymbolicVariable().getId() for v in ast.search(node, t.AST_NODE.VARIABLE)]}

    try:
        node = build(arg["expr"])
        before, output, ir = snapshot(node), None, None
        if arg["op"] in ("lift", "expression"):
            obj = ctx.newSymbolicExpression(node) if arg["op"] == "expression" else node
            ir = ctx.liftToLLVM(obj, fname=arg["fname"], optimize=arg["optimize"])
        elif arg["op"] == "simplify":
            output = ctx.simplify(node, llvm=True)
        elif arg["op"] == "dispatch":
            output = ctx.simplify(node, solver=True, llvm=True)
        else:
            ctx.reset()
            ir = ctx.liftToLLVM(node, fname=arg["fname"], optimize=arg["optimize"])
        result = {"input_before": before, "input_after": snapshot(node), "ir": ir,
                  "output": snapshot(output) if output is not None else None,
                  "values_after": [str(ctx.getConcreteVariableValue(v[0])) for _, v in sorted(variables.items())],
                  "live_ids": sorted(ctx.getSymbolicVariables()), "next_id": ctx.newSymbolicVariable(8).getId(),
                  "updated_values": []}
        for value in arg["updates"]:
            for index, (variable, _) in sorted(variables.items()):
                ctx.setConcreteVariableValue(variable, (value + index) & ((1 << variable.getBitSize()) - 1))
            result["updated_values"].append([str(node.evaluate()), str(output.evaluate()) if output is not None else None])
    except (TypeError, ValueError, AttributeError, IndexError) as error:
        result = {"error": str(error)}
    return json.dumps(result, separators=(",", ":"), ensure_ascii=False)
