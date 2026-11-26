"""Characterize native explicit callback dispatch and external input hydration."""

from functools import cache
import json
from pathlib import Path
import sys
from aarch64_dataflow import _native, _node
from explicit_callback_callbacks import install


@cache
def _observers():
    """Load length-checked observers of the unchanged native public interfaces."""
    _native()
    root = Path(__file__).resolve().parents[1]
    for folder in ("explicit-callback", "concrete-state", "engine-lifecycle"):
        sys.path.insert(0, str(root / (folder + "-fixtures/native-build/Release")))
    import _explicit_callback_oracle as native
    import _concrete_state_oracle as state
    import _engine_lifecycle_oracle as lifecycle
    return native, state, lifecycle


def scenario(request: str) -> str:
    """Return exact events, guards, LEA changes and executable lazy-input results."""
    try:
        arg = json.loads(request)
        bounds = dict(arch=4, operand=5, kind=5, hook=7, state=3, entry=2)
        if not isinstance(arg, dict) or set(arg) != set(bounds): return '"invalid request"'
        if any(type(arg[k]) is not int or not 0 <= arg[k] < n for k, n in bounds.items()): return '"invalid request"'
    except (ValueError, TypeError): return '"invalid request"'
    t, _ = _native()
    native, state, lifecycle = _observers()
    arch = t.ARCH.AARCH64 if arg["arch"] == 1 else t.ARCH.ARM32
    ctx = t.TritonContext(arch) if arg["arch"] else t.TritonContext()
    metadata = t.TritonContext(arch)
    regs = [metadata.getRegister(("x" if arg["arch"] == 1 else "r") + str(i)) for i in range(8)]
    size = 8 if arg["arch"] == 1 else 4
    memory = t.MemoryAccess(0x1000, size)
    outputs, events, kept = [], [], []
    ctx.setThumb(arg["arch"] == 3)
    if arg["arch"]:
        ctx.setConcreteRegisterValue(regs[3], 0x1000, False)
        kept.append(ctx.symbolizeRegister(regs[0], "external"))
        kept.append(ctx.symbolizeMemory(memory, "external_memory"))
        kept.extend(ctx.getSymbolicExpressions().values())
    if arg["operand"] == 1:
        metadata.setConcreteRegisterValue(regs[3], 0x1000, False)
        memory.setBaseRegister(regs[3])
        memory.setDisplacement(t.Immediate(8, size))
        metadata.initLeaAst(memory)
    donor = None
    if arg["state"] == 1: lifecycle.control(ctx, "remove")
    if arg["state"] == 2 and arg["arch"]:
        donor = t.TritonContext(arch)
        donor.setConcreteRegisterValue(regs[0], 11, False)
        donor.setConcreteRegisterValue(regs[3], 0x1000, False)
        donor.setConcreteMemoryValue(t.MemoryAccess(0x1000, size), 13, False)
        donor.addCallback(t.CALLBACK.GET_CONCRETE_MEMORY_VALUE, lambda _, m: events.append(["donor-memory", str(m.getAddress())]))
        donor.addCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, lambda _, r: events.append(["donor-register", r.getId()]))
        state.assign(ctx, donor)
    kinds = (t.CALLBACK.GET_CONCRETE_MEMORY_VALUE, t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, t.CALLBACK.SET_CONCRETE_MEMORY_VALUE, t.CALLBACK.SET_CONCRETE_REGISTER_VALUE, t.CALLBACK.SYMBOLIC_SIMPLIFICATION)
    install(ctx, t, native, arg, regs, memory, events)

    def capture(name, operation):
        """Preserve errors alongside all mutations completed before each failure."""
        try: outputs.append([name, operation()])
        except Exception as error: outputs.append([name, {"error": str(error)}])

    def dispatch():
        """The overload is selected independently of the requested callback kind."""
        if arg["operand"] == 4:
            native.dispatch(ctx, 1, t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, regs[0])
            return native.dispatch(ctx, 0, t.CALLBACK.GET_CONCRETE_MEMORY_VALUE, memory)
        return native.dispatch(ctx, int(arg["operand"] >= 2), kinds[arg["kind"]], memory if arg["operand"] < 2 else regs[0] if arg["operand"] == 2 else None)

    def work():
        """Drive external events twice, then inspect state and execute a complete caller."""
        capture("first", dispatch)
        capture("second", dispatch)
        capture("memory", lambda: [str(memory.getAddress()), None if memory.getLeaAst() is None else _node(memory.getLeaAst())])
        capture("physical", lambda: [str(ctx.getConcreteRegisterValue(regs[0], False)), str(ctx.getConcreteRegisterValue(regs[3], False)), str(ctx.getConcreteMemoryValue(t.MemoryAccess(0x1000, size), False))])
        capture("symbolic", lambda: [ctx.isRegisterSymbolized(regs[0]), ctx.isMemorySymbolized(t.MemoryAccess(0x1000, size))])
        if arg["arch"]:
            capture("read-register", lambda: str(ctx.getConcreteRegisterValue(regs[0])))
            capture("read-memory", lambda: str(ctx.getConcreteMemoryValue(t.MemoryAccess(0x1000, size))))
    def finish():
        """Clear after a scoped callback returns so its active native iterator remains valid."""
        ctx.clearCallbacks()
        capture("after-clear", dispatch)
        if arg["operand"] == 4 and arg["arch"] and arg["state"] != 1:
            codes = (0xf9400061, 0x8b010002, 0xf9000462) if arg["arch"] == 1 else (0xe5931000, 0xe0802001, 0xe5832004) if arg["arch"] == 2 else (0x6819, 0x1842, 0x605a)
            faults = []
            for index, code in enumerate(codes):
                inst = t.Instruction(code.to_bytes(2 if arg["arch"] == 3 else 4, "little"))
                inst.setAddress(0x4000 + index * (2 if arg["arch"] == 3 else 4))
                faults.append(int(ctx.processing(inst)))
                kept.extend(inst.getSymbolicExpressions())
            capture("program", lambda: [faults, str(ctx.getConcreteRegisterValue(regs[2], False)), str(ctx.getConcreteMemoryValue(t.MemoryAccess(0x1000 + size, size), False))])

    if arg["entry"]:
        def callback(owner, node):
            """Enter the same work through the live scoped symbolic callback owner."""
            events.append(["enter"])
            work()
            events.append(["leave"])
            return node
        ctx.addCallback(t.CALLBACK.SYMBOLIC_SIMPLIFICATION, callback)
        capture("trigger", lambda: native.dispatch(ctx, 2, t.CALLBACK.SYMBOLIC_SIMPLIFICATION, None))
    else: work()
    finish()
    return json.dumps(dict(outputs=outputs, events=events), separators=(",", ":"))
