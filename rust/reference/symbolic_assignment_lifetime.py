"""Observe old SSA dependency expiry inside native manual-assignment SET callbacks."""

import json
from aarch64_dataflow import _native


def lifetime(request: str) -> str:
    """Return dependency liveness before and after replacing the source root during SET."""
    try:
        arg = json.loads(request)
        if not isinstance(arg, dict) or set(arg) != {"arch", "memory", "fold"}: return '"invalid request"'
        if any(type(arg[key]) is not int or not 0 <= arg[key] < 2 for key in arg): return '"invalid request"'
    except (ValueError, TypeError):
        return '"invalid request"'
    t, _ = _native()
    ctx = t.TritonContext(t.ARCH.ARM32 if arg["arch"] else t.ARCH.AARCH64)
    width = 32 if arg["arch"] else 64
    ast = ctx.getAstContext()
    old = ctx.newSymbolicExpression(ast.bv(42, width), "old")
    old_id = old.getId()
    ref = ast.reference(old)
    source = ctx.newSymbolicExpression(ref, "source")
    del old, ref
    ctx.setMode(t.MODE.CONSTANT_FOLDING, bool(arg["fold"]))
    events = []

    def callback(owner, operand, value):
        """Replace the only live source reference after capturing the outer physical value."""
        events.append([str(value), owner.isSymbolicExpressionExists(old_id)])
        source.setAst(ast.bv(99, width))
        events.append(owner.isSymbolicExpressionExists(old_id))

    if arg["memory"]:
        ctx.addCallback(t.CALLBACK.SET_CONCRETE_MEMORY_VALUE, callback)
        memory = t.MemoryAccess(0x1000, width // 8)
        ctx.assignSymbolicExpressionToMemory(source, memory)
        physical = ctx.getConcreteMemoryValue(memory, False)
    else:
        ctx.addCallback(t.CALLBACK.SET_CONCRETE_REGISTER_VALUE, callback)
        register = ctx.registers.r0 if arg["arch"] else ctx.registers.x0
        ctx.assignSymbolicExpressionToRegister(source, register)
        physical = ctx.getConcreteRegisterValue(register, False)
    return json.dumps([events, ctx.isSymbolicExpressionExists(old_id), str(physical), str(source.getAst().evaluate())], separators=(",", ":"))
