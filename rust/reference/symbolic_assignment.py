"""Characterize complete manual symbolic state injection and ARM callers."""

import json
from pathlib import Path
import sys
from aarch64_dataflow import _native, _node
from symbolic_assignment_callbacks import install


def scenario(request: str) -> str:
    """Return exact assignment, callback, symbolic membership and ARM observations."""
    try:
        arg = json.loads(request)
        bounds = dict(arch=4, mode=4, seed=3, action=6, hook=8, entry=2)
        if not isinstance(arg, dict) or set(arg) != set(bounds): return '"invalid request"'
        if any(type(arg[key]) is not int or not 0 <= arg[key] < limit for key, limit in bounds.items()): return '"invalid request"'
    except (ValueError, TypeError):
        return '"invalid request"'
    t, _ = _native()
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "symbolic-assignment-fixtures/native-build/Release"))
    import _symbolic_assignment_oracle as native
    arm = arg["arch"] in (1, 2)
    ctx = t.TritonContext() if arg["arch"] == 3 else t.TritonContext(t.ARCH.ARM32 if arm else t.ARCH.AARCH64)
    donor = t.TritonContext(t.ARCH.ARM32 if arm else t.ARCH.AARCH64)
    regs = [getattr(donor.registers, ("r" if arm else "x") + str(i)) for i in range(8)]
    width, size = (32, 4) if arm else (64, 8)
    address = (1 << 64) - size // 2 if arg["action"] == 5 else 0x1000
    mem, out = t.MemoryAccess(address, size), t.MemoryAccess((address + size) % (1 << 64), size)
    events, outputs, kept = [], [], []

    def capture(name, operation):
        """Retain errors alongside all mutations that preceded them."""
        try: outputs.append([name, operation()])
        except Exception as error: outputs.append([name, {"error": str(error)}])

    if arg["arch"] == 3:
        expr = donor.newSymbolicExpression(donor.getAstContext().bv(5, width))
        for name, operation in (("register", lambda: ctx.assignSymbolicExpressionToRegister(expr, regs[0])), ("memory", lambda: ctx.assignSymbolicExpressionToMemory(expr, mem)), ("query", lambda: ctx.isMemorySymbolized(mem)), ("range", lambda: native.range_query(ctx, 0, 0))):
            capture(name, operation)
        return json.dumps(dict(outputs=outputs, events=events), separators=(",", ":"))
    ctx.setThumb(arg["arch"] == 2)
    ctx.setMode(t.MODE.PC_TRACKING_SYMBOLIC, False)
    if arg["mode"] in (1, 3): ctx.setMode(t.MODE.ALIGNED_MEMORY, True)
    if arg["mode"] == 2: ctx.setMode(t.MODE.MEMORY_ARRAY, True)
    if arg["mode"] == 3: ctx.setMode(t.MODE.ONLY_ON_SYMBOLIZED, True)
    ctx.setConcreteRegisterValue(regs[0], 37)
    ctx.setConcreteRegisterValue(regs[3], address & ((1 << width) - 1))
    ctx.setConcreteMemoryValue(mem, 5)
    ast = ctx.getAstContext()
    variable = ctx.newSymbolicVariable(width, "in_輸入")
    variable_node = ast.variable(variable)
    value = (0, 37, (1 << width) - 1)[arg["seed"]]
    ctx.setConcreteVariableValue(variable, value)
    root = ast.bvadd(variable_node, ast.bv(5, width)) if arg["action"] != 4 else ast.bv((value + 5) % (1 << width), width)
    expr = ctx.newSymbolicExpression(root, "injected")
    small = ctx.newSymbolicExpression(ast.bv(7, 8), "small")
    replacement = ast.bv(0x12345678, width)
    active = [True]
    install(ctx, t, arg["hook"], events, expr, replacement, active)

    def snapshot():
        """Observe physical state without callbacks and sort only unordered memberships."""
        return [str(ctx.getConcreteRegisterValue(regs[0], False)), str(ctx.getConcreteRegisterValue(regs[2], False)),
            str(ctx.getConcreteMemoryValue(mem, False)), str(ctx.getConcreteMemoryValue(out, False)),
            [ctx.getSymbolicRegister(r).getId() if ctx.getSymbolicRegister(r) else None for r in (regs[0], regs[2])],
            [[str(a), e.getId(), e.isSymbolized()] for a, e in sorted(ctx.getSymbolicMemory().items())],
            [ctx.isMemorySymbolized(mem), native.range_query(ctx, address, size), native.range_query(ctx, address, 0), ctx.isMemorySymbolized(out)],
            [expr.getType(), expr.getOriginRegister().getId(), str(expr.getOriginMemory().getAddress()), expr.getOriginMemory().getSize(), _node(expr.getAst())],
            [[i, e.getType(), e.getComment()] for i, e in sorted(ctx.getSymbolicExpressions().items())]]

    def work():
        """Inject expressions, run a complete consumer, then concretize and inspect the owners."""
        capture("before", snapshot)
        target = getattr(donor.registers, "n" if arm else "w0") if arg["action"] == 1 else regs[0]
        capture("assign-register", lambda: ctx.assignSymbolicExpressionToRegister(small if arg["action"] == 2 else expr, target))
        capture("register-state", snapshot)
        capture("assign-memory", lambda: ctx.assignSymbolicExpressionToMemory(small if arg["action"] == 3 else expr, mem))
        capture("memory-state", snapshot)
        active[0] = False
        if arg["action"] != 5:
            codes = (0xf9400061, 0x8b010002, 0xf9000462) if not arm else (0xe5931000, 0xe0802001, 0xe5832004)
            if arg["arch"] == 2: codes = (0x6819, 0x1842, 0x605a)
            for index, code in enumerate(codes):
                inst = t.Instruction(code.to_bytes(2 if arg["arch"] == 2 else 4, "little"))
                inst.setAddress(0x4000 + index * (2 if arg["arch"] == 2 else 4))
                capture("instruction", lambda: int(ctx.processing(inst)))
                kept.extend(inst.getSymbolicExpressions())
        capture("executed", snapshot)
        capture("concretize", lambda: ctx.concretizeMemory(mem))
        capture("after", snapshot)
    if arg["entry"]:
        def callback(owner, register):
            """Exercise the same operations through a live concrete-read callback owner."""
            events.append(["entry", register.getId()])
            work()
        ctx.addCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, callback)
        capture("callback", lambda: str(ctx.getConcreteRegisterValue(regs[7])))
    else:
        work()
    return json.dumps(dict(outputs=outputs, events=events), separators=(",", ":"))
