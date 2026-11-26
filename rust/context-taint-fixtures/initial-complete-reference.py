"""Characterize complete Context taint operations against the pinned native library."""

import json
from pathlib import Path
import sys
from aarch64_dataflow import _native

INVALID = '"invalid request"'


def complete(request: str) -> str:
    """Return taint, symbolic owners, concrete values and callback observations."""
    try:
        arg = json.loads(request)
        bounds = dict(arch=4, mode=4, seed=4, action=5, entry=3)
        if not isinstance(arg, dict) or set(arg) != set(bounds): return INVALID
        if any(type(arg[key]) is not int or not 0 <= arg[key] < limit for key, limit in bounds.items()): return INVALID
    except (ValueError, TypeError):
        return INVALID
    t, _ = _native()
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "context-taint-fixtures/native-build/Release"))
    import _context_taint_oracle as native
    arm = arg["arch"] in (1, 2)
    ctx = t.TritonContext() if arg["arch"] == 3 else t.TritonContext(t.ARCH.ARM32 if arm else t.ARCH.AARCH64)
    metadata = t.TritonContext(t.ARCH.ARM32 if arm else t.ARCH.AARCH64)
    regs = [getattr(metadata.registers, ("r" if arm else "x") + str(i)) for i in range(8)]
    size = 4 if arm else 8
    src, dst = t.MemoryAccess(0x1000, size), t.MemoryAccess(0x1000 + size, size)
    imm = t.Immediate(1, size)
    outputs, events, kept = [], [], []

    def capture(name, operation):
        """Retain native failures and all preceding mutations in operation order."""
        try: outputs.append([name, operation()])
        except Exception as error: outputs.append([name, {"error": str(error)}])

    if arg["arch"] == 3:
        for name, operation in (
            ("memory", ctx.getTaintedMemory), ("registers", ctx.getTaintedRegisters),
            ("generic-query", lambda: native.is_tainted(ctx, 1 if arm else 2)),
            ("range-query", lambda: native.range_query(ctx, 0, 0)),
            ("memory-query", lambda: ctx.isMemoryTainted(src)),
            ("register-query", lambda: ctx.isRegisterTainted(regs[0])),
            ("memory-set", lambda: ctx.setTaintMemory(src, True)),
            ("register-set", lambda: ctx.setTaintRegister(regs[0], True)),
            ("generic-set", lambda: native.set_taint(ctx, 0, True)),
            ("byte-on", lambda: ctx.taintMemory(0)), ("byte-off", lambda: ctx.untaintMemory(0)),
            ("assignment", lambda: ctx.taintAssignment(regs[1], regs[0])),
            ("union", lambda: ctx.taintUnion(regs[1], regs[0])),
            ("expressions", ctx.getTaintedSymbolicExpressions)):
            capture(name, operation)
        return json.dumps(dict(outputs=outputs, events=events), separators=(",", ":"))

    ctx.setThumb(arg["arch"] == 2)
    if arg["mode"] == 1: ctx.setMode(t.MODE.ALIGNED_MEMORY, True)
    if arg["mode"] == 2: ctx.setMode(t.MODE.MEMORY_ARRAY, True)
    if arg["mode"] == 3: ctx.setMode(t.MODE.TAINT_THROUGH_POINTERS, True)
    ctx.setConcreteRegisterValue(regs[0], 37)
    ctx.setConcreteRegisterValue(regs[3], 0x1000)
    ctx.setConcreteMemoryValue(src, 5)
    ctx.symbolizeRegister(regs[0], "input")
    ctx.symbolizeMemory(src, "bytes")
    # Keep every owner alive so propagation's expression flags remain observable.
    kept += list(ctx.getSymbolicExpressions().values())
    if arg["seed"] & 1: ctx.setTaintRegister(regs[0], True)
    if arg["seed"] & 2: ctx.setTaintMemory(src, True)
    src.setBaseRegister(regs[0])
    dst.setBaseRegister(regs[1])

    def snapshot():
        """Use stable set order without changing byte or operation ordering."""
        expressions = sorted(ctx.getSymbolicExpressions().values(), key=lambda e: e.getId())
        return dict(memory=[str(a) for a in sorted(ctx.getTaintedMemory())],
            registers=sorted(r.getId() for r in ctx.getTaintedRegisters()),
            queries=[ctx.isRegisterTainted(regs[0]), ctx.isRegisterTainted(regs[1]), ctx.isRegisterTainted(regs[2]), ctx.isMemoryTainted(src), ctx.isMemoryTainted(dst), native.range_query(ctx, src.getAddress(), size), native.range_query(ctx, src.getAddress(), 0), native.is_tainted(ctx, 0), native.is_tainted(ctx, 1 if arm else 2), native.is_tainted(ctx, 3 if arm else 4)],
            expressions=[[e.getId(), e.isTainted()] for e in expressions],
            tainted=sorted(e.getId() for e in ctx.getTaintedSymbolicExpressions()),
            physical=[str(ctx.getConcreteRegisterValue(r, False)) for r in regs[:3]] + [str(ctx.getConcreteMemoryValue(m, False)) for m in (src, dst)])

    def work():
        """Exercise one complete storage, propagation, error or ARM caller workload."""
        capture("before", snapshot)
        if arg["action"] == 0:
            for name, operation in (
                ("byte-on", lambda: ctx.taintMemory(0xffffffffffffffff)),
                ("byte-off", lambda: ctx.untaintMemory(0xffffffffffffffff)),
                ("reg-on", lambda: ctx.taintRegister(regs[1])),
                ("reg-off", lambda: ctx.untaintRegister(regs[1])),
                ("mem-on", lambda: ctx.taintMemory(dst)),
                ("mem-off", lambda: ctx.untaintMemory(dst)),
                ("generic-imm", lambda: native.set_taint(ctx, 0, True)),
                ("generic-reg", lambda: native.set_taint(ctx, 1 if arm else 2, True)),
                ("generic-mem", lambda: native.set_taint(ctx, 3, False))):
                capture(name, operation)
        elif arg["action"] in (1, 2):
            operation = ctx.taintAssignment if arg["action"] == 1 else ctx.taintUnion
            for name, destination, source in (("reg-reg", regs[1], regs[0]), ("mem-reg", dst, regs[0]), ("reg-mem", regs[2], src), ("mem-mem", dst, src), ("reg-imm", regs[1], imm), ("mem-imm", dst, imm)):
                capture(name, lambda d=destination, s=source: operation(d, s))
                capture(name + "-state", snapshot)
        elif arg["action"] == 3:
            capture("bad-assignment", lambda: ctx.taintAssignment(imm, regs[0]))
            capture("bad-union", lambda: ctx.taintUnion(imm, dst))
            alias = getattr(metadata.registers, "r0" if arm else "w0")
            capture("alias-clear", lambda: ctx.setTaintRegister(alias, False))
            capture("set-memory", lambda: ctx.setTaintMemory(dst, True))
            capture("set-register", lambda: ctx.setTaintRegister(regs[1], True))
        else:
            codes = ((0xf9400061, 0x8b010002, 0xf9000462) if not arm else (0xe5931000, 0xe0802001, 0xe5832004))
            if arg["arch"] == 2: codes = (0x6819, 0x1842, 0x605a)
            for index, code in enumerate(codes):
                inst = t.Instruction(code.to_bytes(2 if arg["arch"] == 2 else 4, "little"))
                inst.setAddress(0x4000 + index * (2 if arg["arch"] == 2 else 4))
                fault = ctx.processing(inst)
                kept.extend(inst.getSymbolicExpressions())
                outputs.append(["instruction", [int(fault), inst.isTainted(), ctx.isRegisterTainted(regs[2]), ctx.isMemoryTainted(dst)]])
            capture("manual-clear", lambda: ctx.taintAssignment(dst, imm))
        capture("after", snapshot)

    if arg["entry"]:
        def callback(owner, register):
            """Run through the live scoped Context and retain failed suppression."""
            events.append(register.getId())
            work()
            if arg["entry"] == 2: raise RuntimeError("taint callback stopped")
        ctx.addCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, callback)
        capture("callback", lambda: str(ctx.getConcreteRegisterValue(regs[7])))
        if arg["entry"] == 2: capture("retry", lambda: str(ctx.getConcreteRegisterValue(regs[7])))
    else:
        work()
    capture("final", snapshot)
    return json.dumps(dict(outputs=outputs, events=events), separators=(",", ":"))
