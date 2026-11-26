"""Observe complete Python/SMT trace exports using only the pinned native implementation."""

from functools import cache
import json
from pathlib import Path
from aarch64_dataflow import _native

INVALID = '"invalid request"'


@cache
def _programs():
    """Load immutable input graphs and ARM caller programs."""
    return json.loads((Path(__file__).resolve().parents[1] / "symbolic-export-fixtures/programs.json").read_text(encoding="utf-8"))


def _build(fixture, t):
    """Build native graph owners or execute a complete native ARM caller."""
    ctx = t.TritonContext(t.ARCH.ARM32 if fixture.get("arch") == "arm32" else t.ARCH.AARCH64)
    ast = ctx.getAstContext()
    nodes, expressions = {}, {}
    if "code" in fixture:
        ctx.setThumb(fixture["thumb"])
        if fixture["mode"]:
            ctx.setMode(t.MODE.AST_OPTIMIZATIONS if fixture["mode"] == 1 else t.MODE.CONSTANT_FOLDING, True)
        for name in (("x0", "x1") if fixture["arch"] == "aarch64" else ("r0", "r1")):
            ctx.setConcreteRegisterValue(getattr(ctx.registers, name), 37)
            ctx.symbolizeRegister(getattr(ctx.registers, name), name + "_input")
        for code in fixture["code"]:
            inst = t.Instruction(bytes.fromhex(code))
            inst.setAddress(0x4000 + len(expressions) * 4)
            ctx.processing(inst)
            expressions.update({str(e.getId()): e for e in inst.getSymbolicExpressions()})
        expr = ctx.getSymbolicRegister(getattr(ctx.registers, fixture["register"]))
        return ctx, expr, expressions
    for op, name, *args in fixture["ops"]:
        if op == "var":
            variable = ctx.newSymbolicVariable(args[0], args[1])
            nodes[name] = ast.variable(variable)
        elif op == "bv": nodes[name] = ast.bv(int(args[0]), args[1])
        elif op == "expr": expressions[name] = ctx.newSymbolicExpression(nodes[args[0]], args[1])
        elif op == "ref": nodes[name] = ast.reference(expressions[args[0]])
        elif op == "replace": expressions[name].setAst(nodes[args[0]])
        elif op == "disassembly": expressions[name].setDisassembly(args[0])
        elif op == "array": nodes[name] = ast.array(args[0])
        elif op == "select": nodes[name] = ast.select(nodes[args[0]], args[1])
        elif op == "store": nodes[name] = ast.store(nodes[args[0]], args[1], nodes[args[2]])
        elif op == "extract": nodes[name] = ast.extract(args[0], args[1], nodes[args[2]])
        elif op in ("sx", "zx"): nodes[name] = getattr(ast, op)(args[0], nodes[args[1]])
        elif op in ("bvrol", "bvror"): nodes[name] = getattr(ast, op)(nodes[args[1]], args[0])
        elif op == "forall": nodes[name] = ast.forall([nodes[args[0]]], nodes[args[1]])
        elif op in ("land", "lor", "lxor", "concat"): nodes[name] = getattr(ast, op)([nodes[a] for a in args])
        else: nodes[name] = getattr(ast, op)(*[nodes[a] for a in args])
    if fixture.get("unconfigured"):
        ctx = t.TritonContext()
    return ctx, expressions[fixture["target"]], (nodes, expressions)


def scenario(request: str) -> str:
    """Return exact exports, errors, slices and representation changes for a structured request."""
    try:
        arg = json.loads(request)
        if not isinstance(arg, dict) or set(arg) != {"case", "representation", "comments", "assertions"}:
            return INVALID
        if type(arg["case"]) is not int or not 0 <= arg["case"] < len(_programs()): return INVALID
        if type(arg["representation"]) is not int or not 0 <= arg["representation"] < 3: return INVALID
        if type(arg["comments"]) is not bool or type(arg["assertions"]) is not bool: return INVALID
    except (ValueError, TypeError):
        return INVALID
    t, _ = _native()
    ctx, expr, owners = _build(_programs()[arg["case"]], t)
    ctx.setAstRepresentationMode(arg["representation"])
    result = {"exports": []}
    for kind in ("python", "smt", "python"):
        try:
            text = ctx.liftToPython(expr, arg["comments"]) if kind == "python" else ctx.liftToSMT(expr, arg["assertions"], arg["comments"])
            row = {"text": text}
        except Exception as error:
            row = {"error": str(error)}
        row["mode"] = ctx.getAstRepresentationMode()
        result["exports"].append(row)
    return json.dumps(result, ensure_ascii=False, separators=(",", ":"))
