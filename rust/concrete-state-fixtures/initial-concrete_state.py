"""Characterize native concrete-state transplant, callback provenance and ARM callers."""

import json
from pathlib import Path
import sys
from aarch64_dataflow import _native


def scenario(request: str) -> str:
    """Return exact physical, symbolic, callback, decoder and independent-copy observations."""
    try:
        arg = json.loads(request)
        bounds = dict(arch=6, mode=3, seed=3, hook=5, action=4, entry=2)
        if not isinstance(arg, dict) or set(arg) != set(bounds): return '"invalid request"'
        if any(type(arg[key]) is not int or not 0 <= arg[key] < limit for key, limit in bounds.items()): return '"invalid request"'
    except (ValueError, TypeError):
        return '"invalid request"'
    t, _ = _native()
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "concrete-state-fixtures/native-build/Release"))
    import _concrete_state_oracle as native
    arm = arg["arch"] in (1, 2)
    arch = t.ARCH.ARM32 if arm else t.ARCH.AARCH64
    source = t.TritonContext() if arg["arch"] in (4, 5) else t.TritonContext(arch)
    target = t.TritonContext() if arg["arch"] in (3, 5) else t.TritonContext(t.ARCH.ARM32 if arg["arch"] == 4 else arch)
    events, outputs = [], []

    def capture(name, operation):
        """Keep errors together with earlier state mutations."""
        try: outputs.append([name, operation()])
        except Exception as error: outputs.append([name, {"error": str(error)}])

    if arg["arch"] >= 3:
        capture("assign", lambda: native.assign(target, source))
        return json.dumps(dict(outputs=outputs, events=events), separators=(",", ":"))
    width, size = (32, 4) if arm else (64, 8)
    names = [("r" if arm else "x") + str(i) for i in range(5)]
    regs = [getattr(target.registers, name) for name in names]
    mem, out = t.MemoryAccess(0x1000, size), t.MemoryAccess(0x1000 + size, size)
    value = (0, 37, (1 << width) - 1)[arg["seed"]]
    source.setConcreteRegisterValue(regs[0], value)
    source.setConcreteRegisterValue(regs[3], 0x1000)
    source.setConcreteMemoryValue(mem, 5)
    source.setConcreteMemoryAreaValue((1 << 64) - 2, b"\x00\x81\x00")
    native.exclusive(source, 0x1000, size, True)
    source.setThumb(arg["arch"] != 2)
    target.setThumb(arg["arch"] == 2)
    target.setMode(t.MODE.PC_TRACKING_SYMBOLIC, False)
    if arg["mode"]: target.setMode(t.MODE.ALIGNED_MEMORY if arg["mode"] == 1 else t.MODE.MEMORY_ARRAY, True)
    target.setConcreteRegisterValue(regs[0], 99)
    target.setConcreteMemoryValue(mem, 17)
    target.setConcreteMemoryAreaValue(0x2000, b"old")
    var = target.symbolizeRegister(regs[0], "target")
    memvar = target.symbolizeMemory(mem, "memory")
    retained = [target.getSymbolicRegister(regs[0]), *target.getSymbolicMemory().values()]
    target.taintRegister(regs[0])
    target.taintMemory(mem)
    ast = target.getAstContext()
    target.pushPathConstraint(ast.equal(ast.variable(var), ast.bv(99, width)))

    def install(owner, label):
        """Register live hooks after setup so transplant itself must emit no events."""
        for kind, key in ((t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, "rr"), (t.CALLBACK.GET_CONCRETE_MEMORY_VALUE, "mr"), (t.CALLBACK.SET_CONCRETE_REGISTER_VALUE, "rw"), (t.CALLBACK.SET_CONCRETE_MEMORY_VALUE, "mw")):
            def hook(ctx, operand, *values, key=key):
                events.append([label, key])
                if label == "source" and arg["hook"] == 2 and key == "rr":
                    raise TypeError("transplant read failure")
                if label == "source" and arg["hook"] == 3 and key == "rw":
                    ctx.setConcreteRegisterValue(regs[4], 123)
            owner.addCallback(kind, hook)
    if arg["hook"] != 4: install(source, "source")
    install(target, "target")

    def snapshot():
        """Sort only unordered maps and avoid concrete callbacks during observation."""
        return [str(target.getConcreteRegisterValue(regs[0], False)), str(target.getConcreteRegisterValue(regs[2], False)), str(target.getConcreteRegisterValue(regs[4], False)),
            [[str(address), byte] for address, byte in sorted(native.memory(target))], target.isThumb(), native.exclusive(target, 0x1000, size),
            sorted(int(key) for key in target.getSymbolicRegisters()), sorted(str(key) for key in target.getSymbolicMemory()),
            [target.isModeEnabled(t.MODE.ALIGNED_MEMORY), target.isModeEnabled(t.MODE.MEMORY_ARRAY)],
            [target.isRegisterTainted(regs[0]), target.isMemoryTainted(mem)], target.getSizeOfPathConstraints(),
            str(target.getConcreteVariableValue(var)), str(target.getConcreteVariableValue(memvar)),
            [str(expression.getAst().evaluate()) for expression in retained]]

    def work():
        """Use the same capability from owning and callback-scoped callers."""
        capture("before", snapshot)
        capture("assign", lambda: native.assign(target, source))
        capture("copied", snapshot)
        if arg["hook"] == 4: install(source, "source")
        if arg["action"] == 1:
            third = t.TritonContext(arch)
            third.setConcreteRegisterValue(regs[0], 71)
            install(third, "third")
            native.assign(source, third)
            keep.append(third)
        elif arg["action"] == 2:
            native.assign(target, source)
        elif arg["action"] == 3:
            target.setArchitecture(arch)
            target.setThumb(arg["arch"] == 2)
        capture("read", lambda: str(target.getConcreteRegisterValue(regs[0])))
        capture("read-again", lambda: str(target.getConcreteRegisterValue(regs[0])))
        codes = (0xf9400061, 0x8b010002, 0xf9000462) if not arm else (0xe5931000, 0xe0802001, 0xe5832004)
        if arg["arch"] == 2: codes = (0x6819, 0x1842, 0x605a)
        for index, code in enumerate(codes):
            inst = t.Instruction(code.to_bytes(2 if arg["arch"] == 2 else 4, "little"))
            inst.setAddress(0x4000 + index * (2 if arg["arch"] == 2 else 4))
            capture("instruction", lambda: int(target.processing(inst)))
            keep.extend(inst.getSymbolicExpressions())
        capture("executed", snapshot)
        capture("independent", lambda: [str(source.getConcreteRegisterValue(regs[2], False)), str(source.getConcreteMemoryValue(out, False)), str(target.getConcreteMemoryValue(out, False))])
    keep = []
    if not arg["entry"]: work()
    else:
        fired = [False]
        def scoped(ctx, reg):
            if fired[0]: return
            fired[0] = True
            work()
        target.addCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, scoped)
        capture("entry", lambda: str(target.getConcreteRegisterValue(regs[0])))
    return json.dumps(dict(outputs=outputs, events=events), separators=(",", ":"))
