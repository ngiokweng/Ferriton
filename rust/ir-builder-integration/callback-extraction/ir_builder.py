"""Characterize the complete pinned ARM IR-builder module and custom consumers."""

from functools import cache
import json
from pathlib import Path
import sys
from aarch64_dataflow import _native, _node, _instruction


@cache
def _observer():
    """Load the separate observer after the fingerprinted native runtime."""
    _native()
    root = Path(__file__).resolve().parents[1]
    sys.path.insert(0, str(root / "ir-builder-fixtures/native-build/Release"))
    from explicit_callback import _observers
    _, _, lifecycle = _observers()
    import _ir_builder_oracle
    return _ir_builder_oracle, lifecycle


def scenario(request: str) -> str:
    """Return exact effects, cleanup, callback order and ARM consumer results."""
    try:
        arg = json.loads(request)
        bounds = dict(arch=3, mode=4, seed=3, path=8, entry=3, hook=5, shape=3)
        if not isinstance(arg, dict) or set(arg) != set(bounds): return '"invalid request"'
        if any(type(arg[k]) is not int or not 0 <= arg[k] < n for k, n in bounds.items()): return '"invalid request"'
    except (ValueError, TypeError, RecursionError): return '"invalid request"'
    t, _ = _native()
    native, lifecycle = _observer()
    a64, thumb = arg["arch"] == 0, arg["arch"] == 2
    ctx = t.TritonContext(t.ARCH.AARCH64 if a64 else t.ARCH.ARM32)
    ctx.setThumb(thumb)
    size = 8 if a64 else 4
    regs = [ctx.getRegister(("x" if a64 else "r") + str(i)) for i in range(4)]
    value = 37 if arg["seed"] < 2 else (1 << (size * 8)) - 1
    ctx.setConcreteRegisterValue(regs[0], value, False)
    ctx.setConcreteRegisterValue(regs[3], 0x1000, False)
    ctx.setConcreteRegisterValue(ctx.registers.pc, 0x4000, False)
    kept, outputs, events = [], [], []
    if arg["seed"]:
        kept.append(ctx.symbolizeRegister(regs[0], "input"))
    ast = ctx.getAstContext()
    source, constant = ctx.getRegisterAst(regs[0]), ast.bv(5, size * 8)
    inst = t.Instruction(b"\0" * (2 if thumb else 4))
    inst.setAddress(0 if arg["shape"] != 1 else 0x5000)
    memory = t.MemoryAccess(0x1000, size)
    native.seed(inst, regs[0], constant, source, memory, arg["shape"])
    old = ctx.createSymbolicVolatileExpression(inst, constant, "old")
    native.mark(old, arg["shape"] == 2)
    kept.append(old)
    ctx.setMode(t.MODE.ONLY_ON_SYMBOLIZED, arg["mode"] in (1, 3))
    ctx.setMode(t.MODE.ONLY_ON_TAINTED, arg["mode"] in (2, 3))
    fired = False

    def capture(name, operation):
        """Retain ordinary failures and the state that precedes each one."""
        try: outputs.append([name, operation()])
        except Exception as error: outputs.append([name, {"error": str(error)}])

    def snapshot(target):
        """Observe complete instruction state plus operand LEAs and undefined registers."""
        def effects(items, kind):
            return [[str(o.getId() if kind == "reg" else o.getAddress() if kind == "mem" else o.getValue()), o.getBitSize(), None if n is None else _node(n)] for o, n in items]
        result = dict(address=str(target.getAddress()), size=target.getSize(), type=target.getType(), text=str(target), tainted=target.isTainted(), symbolized=target.isSymbolized(), update_flags=target.isUpdateFlag(), writeback=target.isWriteBack(), reads=effects(target.getReadRegisters(), "reg"), writes=effects(target.getWrittenRegisters(), "reg"), loads=effects(target.getLoadAccess(), "mem"), stores=effects(target.getStoreAccess(), "mem"), immediates=effects(target.getReadImmediates(), "imm"), expressions=[[e.getId(), e.getType(), e.getComment(), e.isTainted(), _node(e.getAst())] for e in target.getSymbolicExpressions()])
        result["taken"] = target.isConditionTaken()
        result["undefined"] = sorted(r.getId() for r in target.getUndefinedRegisters())
        result["leas"] = [None if o.getLeaAst() is None else _node(o.getLeaAst()) for o in target.getOperands() if type(o).__name__ == "MemoryAccess"]
        return result

    def read(owner, register):
        nonlocal fired
        events.append(["read", register.getId(), len(inst.getSymbolicExpressions()), str(inst.getAddress())])
        if register.getId() == owner.registers.pc.getId() and not fired:
            fired = True
            if arg["hook"] == 1: owner.setConcreteRegisterValue(register, 0x6000, False)
            if arg["hook"] == 2: raise RuntimeError("builder-pc-stop")

    def simplify(owner, node):
        nonlocal fired
        events.append(["simplify", *_node(node)])
        if not fired and arg["hook"] in (3, 4):
            fired = True
            if arg["hook"] == 4: raise RuntimeError("builder-simplify-stop")
            nested = t.Instruction()
            nested.setAddress(0x9000)
            native.control(owner, nested, "pre")
            native.control(owner, nested, "post")
            events.append(["nested", str(nested.getAddress()), len(nested.getSymbolicExpressions())])
        return node

    if arg["hook"]:
        ctx.addCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, read)
        ctx.addCallback(t.CALLBACK.SYMBOLIC_SIMPLIFICATION, simplify)

    def custom():
        """Install real custom register/store effects before native postprocessing."""
        root = source + constant
        reg = ctx.createSymbolicRegisterExpression(inst, root, regs[1], "custom register")
        native.mark(reg, arg["shape"] == 2)
        kept.append(reg)
        mem = ctx.createSymbolicMemoryExpression(inst, root, memory, "custom store")
        native.mark(mem, arg["shape"] == 2)
        kept.append(mem)
        return str(root.evaluate())

    def consume():
        """Ordinary ISA execution consumes the custom result and adds one."""
        code = 0x91000422 if a64 else 0x1c4a if thumb else 0xe2812001
        target = t.Instruction(code.to_bytes(2 if thumb else 4, "little"))
        target.setAddress(0x8000)
        fault = ctx.processing(target)
        kept.extend(target.getSymbolicExpressions())
        return [int(fault), str(ctx.getConcreteRegisterValue(regs[2], False)), snapshot(target)]

    def builds():
        """Exercise real native instruction/block loops including first fault and branch checks."""
        nop = 0xd503201f if a64 else 0xbf00 if thumb else 0xe320f000
        branch = 0x14000002 if a64 else 0xe000 if thumb else 0xea000000
        codes = [] if arg["shape"] == 0 else [nop, nop] if arg["shape"] == 1 else [branch, nop]
        block = t.BasicBlock()
        for i, code in enumerate(codes):
            target = t.Instruction(code.to_bytes(2 if thumb else 4, "little"))
            target.setAddress(0xa000 + i * (2 if thumb else 4))
            ctx.disassembly(target)
            block.add(target)
        if arg["path"] == 4:
            target = t.Instruction()
            target.setAddress(0xa000)
            if arg["shape"] == 1:
                target.setOpcode(nop.to_bytes(2 if thumb else 4, "little"))
                ctx.disassembly(target)
            capture("build", lambda: int(native.control(ctx, target, "build")))
            capture("built", lambda: snapshot(target))
            kept.extend(target.getSymbolicExpressions())
        else:
            capture("block", lambda: int(native.control(ctx, block, "block")))
            capture("built", lambda: [snapshot(i) for i in block.getInstructions()])
            for target in block.getInstructions(): kept.extend(target.getSymbolicExpressions())

    def work():
        """Run one complete lifecycle or existing build route through the actual owner."""
        if arg["path"] in (4, 5): builds()
        elif arg["path"] == 7: capture("consumer", consume)
        else:
            if arg["path"] == 6: lifecycle.control(ctx, "remove")
            if arg["path"] != 1:
                capture("pre", lambda: native.control(ctx, inst, "pre"))
                capture("after-pre", lambda: snapshot(inst))
            if arg["path"] == 3: capture("pre-again", lambda: native.control(ctx, inst, "pre"))
            if arg["path"] in (1, 2, 3): capture("custom", custom)
            if arg["path"] != 0:
                capture("post", lambda: native.control(ctx, inst, "post"))
                capture("after-post", lambda: snapshot(inst))
            if arg["path"] == 3: capture("post-again", lambda: native.control(ctx, inst, "post"))
            if arg["path"] == 2: capture("consumer", consume)
        capture("instruction", lambda: snapshot(inst))
        capture("physical", lambda: [str(ctx.getConcreteRegisterValue(r, False)) for r in regs] + [str(ctx.getConcreteRegisterValue(ctx.registers.pc, False)), str(ctx.getConcreteMemoryValue(memory, False))])
        capture("registry", lambda: sorted(ctx.getSymbolicExpressions()))

    if arg["entry"] == 2:
        entered = False
        def scoped(owner, node):
            """Exercise lifecycle operations from an active callback without alias casts."""
            nonlocal entered
            if entered: return node
            entered = True
            events.append(["enter"])
            work()
            events.append(["leave"])
            return node
        ctx.addCallback(t.CALLBACK.SYMBOLIC_SIMPLIFICATION, scoped)
        # The explicit callback route avoids allocating an extra expression or ID.
        from explicit_callback import _observers
        capture("trigger", lambda: _observers()[0].dispatch(ctx, 2, t.CALLBACK.SYMBOLIC_SIMPLIFICATION, None))
    else: work()
    return json.dumps(dict(outputs=outputs, events=events), separators=(",", ":"), sort_keys=True)
