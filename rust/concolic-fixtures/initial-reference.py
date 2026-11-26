"""Characterize Context input replay and path inspection against pinned Triton."""

import json
from pathlib import Path
import sys
from aarch64_dataflow import _native, _node

INVALID = '"invalid request"'


def scenario(request: str) -> str:
    """Return exact retained graph, path, callback and physical-state observations."""
    try:
        arg = json.loads(request)
        bounds = dict(arch=3, seed=5, mode=3, hook=4, action=5)
        if not isinstance(arg, dict) or set(arg) != set(bounds): return INVALID
        if any(type(arg[key]) is not int or not 0 <= arg[key] < limit for key, limit in bounds.items()): return INVALID
    except (ValueError, TypeError):
        return INVALID
    t, _ = _native()
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "concolic-fixtures/native-build/Release"))
    import _concolic_oracle as native
    arm = arg["arch"] != 0
    width = 32 if arm else 64
    size = width // 8
    ctx = t.TritonContext(t.ARCH.ARM32 if arm else t.ARCH.AARCH64)
    ctx.setThumb(arg["arch"] == 2)
    ctx.setMode(t.MODE.PC_TRACKING_SYMBOLIC, False)
    if arg["mode"]: ctx.setMode(t.MODE.ALIGNED_MEMORY if arg["mode"] == 1 else t.MODE.MEMORY_ARRAY, True)
    ast = ctx.getAstContext()
    source = getattr(ctx.registers, "r0" if arm else "x0")
    result = getattr(ctx.registers, "r2" if arm else "x2")
    base = getattr(ctx.registers, "r3" if arg["arch"] == 2 else "r11" if arm else "x10")
    ctx.setConcreteRegisterValue(source, 37)
    ctx.setConcreteRegisterValue(base, 0x1000)
    mem = t.MemoryAccess(0x1000, size)
    ctx.setConcreteMemoryValue(mem, 5)
    register_var = ctx.symbolizeRegister(source, "reg_輸入")
    memory_var = ctx.symbolizeMemory(mem, "mem_input")
    free_var = ctx.newSymbolicVariable(8, "free_input")
    free_node = ast.variable(free_var)
    free_expr = ctx.newSymbolicExpression(free_node, "retained free input")
    if arg["arch"] == 0:
        codes = [word.to_bytes(4, "little") for word in (0xf9400141, 0x8b010002, 0xf9000542, 0xf100a85f, 0x54000040)]
    elif arg["arch"] == 1:
        codes = [word.to_bytes(4, "little") for word in (0xe59b1000, 0xe0802001, 0xe58b2004, 0xe352002a, 0x0a000000)]
    else:
        codes = [word.to_bytes(2, "little") for word in (0x6819, 0x1842, 0x605a, 0x2a2a, 0xd001)]
    instructions = []
    at = 0x4000
    for code in codes:
        inst = t.Instruction(code)
        inst.setAddress(at)
        ctx.processing(inst)
        instructions.append(inst)
        at += len(code)
    expression = ctx.getSymbolicRegister(result)
    events, outputs = [], []
    phase = ["observe"]

    def hook(kind):
        """Inspect the current graph during concrete callbacks without changing ownership."""
        def invoke(owner, operand, *value):
            key = operand.getId() if kind[0] == "r" else operand.getAddress()
            events.append([kind, str(key), str(value[0]) if value else "", str(owner.getConcreteVariableValue(register_var))])
            if phase[0] == "update" and ((arg["hook"] == 2 and kind == "rw") or (arg["hook"] == 3 and kind == "mw")):
                raise RuntimeError("input write blocked")
        return invoke

    if arg["hook"]:
        for kind, callback in (("rr", t.CALLBACK.GET_CONCRETE_REGISTER_VALUE), ("rw", t.CALLBACK.SET_CONCRETE_REGISTER_VALUE), ("mr", t.CALLBACK.GET_CONCRETE_MEMORY_VALUE), ("mw", t.CALLBACK.SET_CONCRETE_MEMORY_VALUE)):
            ctx.addCallback(callback, hook(kind))

    def capture(name, operation):
        """Retain returned values or native errors without hiding partial mutations."""
        try: outputs.append([name, operation()])
        except Exception as error: outputs.append([name, {"error": str(error)}])

    def snapshot():
        """Observe values and persistent taken metadata in an explicit stable query order."""
        out_mem = t.MemoryAccess(0x1000 + size, size)
        count = ctx.getPathPredicateSize()
        counts = native.counts(ctx, 0 if count else 1, count + 1, 0)
        return dict(variables=[str(ctx.getConcreteVariableValue(v)) for v in (register_var, memory_var, free_var)],
            register=str(ctx.getSymbolicRegisterValue(result)), memory=str(ctx.getSymbolicMemoryValue(out_mem)),
            area=bytes(ctx.getSymbolicMemoryValue(0x1000 + size + i) for i in range(size)).hex(),
            byte=ctx.getSymbolicMemoryValue(0x1000 + size),
            physical=[str(ctx.getConcreteRegisterValue(source, False)), str(ctx.getConcreteRegisterValue(result, False)), str(ctx.getConcreteMemoryValue(mem, False)), str(ctx.getConcreteMemoryValue(out_mem, False))],
            predicate=_node(ctx.getPathPredicate()),
            paths=[dict(thread=p.getThreadId(), comment=p.getComment(), branches=[[b["isTaken"], str(b["srcAddr"]), str(b["dstAddr"]), _node(b["constraint"])] for b in p.getBranchConstraints()]) for p in ctx.getPathConstraints()],
            count=counts[0], range=counts[1], thread=counts[2],
            reach=[_node(n) for n in ctx.getPredicatesToReachAddress(at + (2 if arg["arch"] == 2 else 4))],
            slice=sorted(ctx.sliceExpressions(expression)),
            owners=[len(ctx.getSymbolicRegisters()), len(ctx.getSymbolicMemory()), ctx.getSymbolicMemory(0x1000 + size).getId()],
            lookup=[ctx.getSymbolicExpression(expression.getId()).getId(), ctx.isSymbolicExpressionExists(expression.getId()), ctx.getSymbolicVariable(register_var.getId()).getId(), ctx.getSymbolicVariable("mem_input").getId(), ctx.getSymbolicVariable(free_var.getName()).getId()],
            free=_node(free_expr.getAst()))

    capture("before", snapshot)
    value = (0, 1, 37, (1 << (width - 1)), (1 << width) - 1)[arg["seed"]]
    phase[0] = "update"
    capture("register-update", lambda: ctx.setConcreteVariableValue(register_var, value))
    capture("memory-update", lambda: ctx.setConcreteVariableValue(memory_var, value))
    capture("free-update", lambda: ctx.setConcreteVariableValue(free_var, value & 255))
    phase[0] = "observe"
    capture("after", snapshot)
    if arg["action"] == 0:
        capture("overflow", lambda: ctx.setConcreteVariableValue(free_var, 256))
    elif arg["action"] == 1:
        capture("push", lambda: ctx.pushPathConstraint(ast.equal(free_node, ast.bv(value & 255, 8)), "manual\x00路徑"))
        capture("pushed", snapshot)
        capture("pop", ctx.popPathConstraint)
    elif arg["action"] == 2:
        capture("bad-range", lambda: native.counts(ctx, 0, 0, 0))
        capture("missing-expression", lambda: ctx.getSymbolicExpression(999999).getId())
        capture("missing-variable", lambda: ctx.getSymbolicVariable(999999).getId())
        capture("missing-name", lambda: ctx.getSymbolicVariable("missing").getId())
    elif arg["action"] == 3:
        ctx.clearPathConstraints()
        capture("cleared", snapshot)
        ctx.popPathConstraint()
    else:
        replacement = ctx.symbolizeExpression(free_expr.getId(), 8, "replacement")
        ctx.setConcreteVariableValue(replacement, 19)
        capture("replaced", lambda: _node(free_expr.getAst()))
    capture("final", snapshot)
    return json.dumps(dict(outputs=outputs, events=events), ensure_ascii=False, separators=(",", ":"))
