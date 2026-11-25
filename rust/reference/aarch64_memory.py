"""Observe pinned native AArch64 memory programs and bounded multi-block programs."""

from functools import cache
import json
from pathlib import Path

from aarch64_dataflow import _native, _node, _instruction as _data_instruction, SEEDS

INVALID = '"invalid request"'
FIELDS = {"program", "seed", "modes", "entry", "hook"}


@cache
def _programs():
    """Return immutable input bytecode blocks shared with the verification transport."""
    return json.loads((Path(__file__).resolve().parents[1] / "aarch64-memory-fixtures/programs.json").read_text(encoding="utf-8"))


def _instruction(inst):
    """Include control-flow outcome and thread metadata in the retained effect observations."""
    value = _data_instruction(inst)
    for name in ("reads", "writes", "loads", "stores", "immediates"):
        value[name].sort(key=lambda row: (int(row[0]), row[1], json.dumps(row[2], separators=(",", ":"))))
    return value | {"taken": inst.isConditionTaken(), "control_flow": inst.isControlFlow(), "thread": inst.getThreadId()}


def _callbacks(ctx, t, trace, faults, hook):
    """Install ordered native hooks, including failures and reentrant branch execution."""
    fired = False

    def read(owner, register):
        nonlocal fired
        trace.append(["read-register", register.getId(), str(owner.getConcreteRegisterValue(register, False))])
        if hook == 2 and not fired:
            fired = True
            raise RuntimeError("controlflow-read-stop")

    def write(owner, register, value):
        nonlocal fired
        trace.append(["write-register", register.getId(), str(value)])
        if not fired and ((hook == 3 and register.getName() == "x2") or (hook == 4 and register.getName() == "pc")):
            fired = True
            raise RuntimeError("controlflow-write-stop")

    def simplify(owner, node):
        nonlocal fired
        trace.append(["simplify", *_node(node)])
        if hook == 5 and not fired:
            fired = True
            raise RuntimeError("controlflow-simplify-stop")
        if hook == 6 and not fired:
            fired = True
            nested = t.Instruction(bytes.fromhex("08000014"))
            nested.setAddress(0x8000)
            faults.append(owner.processing(nested))
            trace.append(["nested", _instruction(nested)])
        if hook == 7 and not fired:
            fired = True
            owner.taintRegister(owner.registers.z)
            owner.setConcreteRegisterValue(owner.registers.z, 1, False)
        if hook == 8 and not fired:
            fired = True
            # Path push must see the actual expression returned by simplification.
            return owner.getAstContext().bv(0x5000, node.getBitvectorSize())
        return node

    def read_memory(owner, memory):
        nonlocal fired
        trace.append(["read-memory", str(memory.getAddress()), memory.getSize()])
        if hook == 9 and not fired:
            fired = True
            raise RuntimeError("memory-read-stop")
        if hook == 11 and not fired:
            fired = True
            owner.taintMemory(memory.getAddress())
            owner.setConcreteRegisterValue(owner.registers.x11, 0x1020, False)

    def write_memory(owner, memory, value):
        nonlocal fired
        trace.append(["write-memory", str(memory.getAddress()), memory.getSize(), str(value)])
        if hook == 10 and not fired:
            fired = True
            raise RuntimeError("memory-write-stop")

    if hook:
        ctx.addCallback(t.CALLBACK.GET_CONCRETE_MEMORY_VALUE, read_memory)
        ctx.addCallback(t.CALLBACK.SET_CONCRETE_MEMORY_VALUE, write_memory)
    if hook:
        for callback, kind in ((read, t.CALLBACK.GET_CONCRETE_REGISTER_VALUE),
                               (write, t.CALLBACK.SET_CONCRETE_REGISTER_VALUE),
                               (simplify, t.CALLBACK.SYMBOLIC_SIMPLIFICATION)):
            ctx.addCallback(kind, callback)


def _run(owner, t, arg, trace, faults):
    """Follow concrete PCs through bounded public block or instruction operations."""
    blocks = {block["address"]: block for block in _programs()[arg["program"]]["blocks"]}
    for _ in range(16):
        address = owner.getConcreteRegisterValue(owner.registers.pc, False)
        if address not in blocks:
            return
        definition = blocks[address]
        instructions = []
        for index, code in enumerate(definition["code"]):
            inst = t.Instruction(bytes.fromhex(code))
            inst.setAddress(address + 4 * index)
            inst.setThreadId(arg["seed"])
            instructions.append(inst)
        block = t.BasicBlock(instructions)
        try:
            if arg["entry"] in (2, 3, 5):
                owner.disassembly(block, address)
                instructions = block.getInstructions()
            if arg["entry"] in (1, 4):
                faults.append(owner.processing(block, address))
            elif arg["entry"] in (3, 5):
                for index, inst in enumerate(instructions):
                    fault = owner.buildSemantics(inst)
                    if fault:
                        faults.append(fault)
                        return
                    if inst.isControlFlow() and index + 1 < len(instructions):
                        raise RuntimeError("IrBuilder::buildSemantics(): Do not add instructions in a block after a branch instruction.")
                faults.append(0)
            else:
                for inst in instructions:
                    fault = owner.processing(inst) if arg["entry"] == 0 else owner.buildSemantics(inst)
                    faults.append(fault)
                    if fault or inst.isControlFlow():
                        break
        finally:
            if arg["entry"] in (1, 4):
                instructions = block.getInstructions()
            trace.append(["block", str(address), [_instruction(i) for i in instructions]])


def _execute(arg):
    """Observe a native workload, catching intentional callback and decode failures."""
    t, _directory = _native()
    ctx = t.TritonContext(t.ARCH.AARCH64)
    seed, mode = SEEDS[arg["seed"] % 8], arg["modes"]
    for name, enabled in (("ONLY_ON_SYMBOLIZED", mode == 3), ("ONLY_ON_TAINTED", mode == 4),
                          ("PC_TRACKING_SYMBOLIC", mode not in (5, 7)), ("AST_OPTIMIZATIONS", mode == 6), ("SYMBOLIZE_INDEX_ROTATION", mode == 7)):
        ctx.setMode(getattr(t.MODE, name), enabled)
    names = ("x0", "x1", "x2", "x3", "x11", "x30", "pc", "n", "z", "c", "v", "q0", "q1", "q2", "sp")
    for name, value in zip(names, (seed, seed, 0, 3, 0x1000, 0x5000, 0x4000,
                                   arg["seed"] & 1, (arg["seed"] >> 1) & 1,
                                   (arg["seed"] >> 2) & 1, (arg["seed"] >> 3) & 1, seed, seed, 0, 0x1040)):
        ctx.setConcreteRegisterValue(getattr(ctx.registers, name), value, False)
    if mode not in (0, 5):
        for name in ("x1", "x30", "n", "z", "c", "v", "q1"):
            ctx.symbolizeRegister(getattr(ctx.registers, name), name)
    if mode in (2, 4, 7):
        for name in ("x1", "x30", "n", "z", "c", "v", "q1"):
            ctx.taintRegister(getattr(ctx.registers, name))
    ctx.setConcreteMemoryAreaValue(0x0ff0, bytes((index * 37 + arg["seed"] * 17 + 128) & 255 for index in range(96)), False)
    if mode not in (0, 5):
        for offset in range(0, 32, 8):
            ctx.symbolizeMemory(t.MemoryAccess(0x1000 + offset, 8), "memory-" + str(offset))
    if mode in (2, 4, 7):
        for offset in (0, 7, 15, 24, 31):
            ctx.taintMemory(0x1000 + offset)
    trace, faults, error = [], [], None
    _callbacks(ctx, t, trace, faults, arg["hook"])
    try:
        if arg["entry"] in (4, 5):
            def scoped(owner, _register):
                _run(owner, t, arg, trace, faults)
            ctx.addCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, scoped)
            ctx.getConcreteRegisterValue(ctx.registers.x20)
            ctx.removeCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, scoped)
        else:
            _run(ctx, t, arg, trace, faults)
    except Exception as caught:
        error = str(caught)
    registers = {}
    for name in names:
        reg = getattr(ctx.registers, name)
        expr = ctx.getSymbolicRegister(reg)
        registers[name] = [str(ctx.getConcreteRegisterValue(reg, False)), ctx.isRegisterTainted(reg),
                           None if expr is None else [expr.getId(), _node(expr.getAst()), expr.isTainted()]]
    paths = [[p.getThreadId(), [[b["isTaken"], str(b["srcAddr"]), str(b["dstAddr"]), _node(b["constraint"])]
                              for b in p.getBranchConstraints()]] for p in ctx.getPathConstraints()]
    return {"faults": faults, "error": error, "trace": trace, "registers": registers, "paths": paths,
            "predicate": _node(ctx.getPathPredicate()), "memory": ctx.getConcreteMemoryAreaValue(0x0ff0, 96, False).hex(),
            "memory_taint": [ctx.isMemoryTainted(t.MemoryAccess(0x0ff0 + i, 1)) for i in range(96)],
            "symbolic_memory": [[str(a), e.getId(), _node(e.getAst()), e.isTainted()] for a, e in sorted(ctx.getSymbolicMemory().items())]}


def scenario(request: str) -> str:
    """Return native observations for a validated JSON request; invalid inputs return a sentinel."""
    try:
        arg = json.loads(request)
        if not isinstance(arg, dict) or arg.keys() != FIELDS or any(type(arg[k]) is not int for k in FIELDS):
            return INVALID
        if not (0 <= arg["program"] < len(_programs()) and 0 <= arg["seed"] < 16
                and 0 <= arg["modes"] < 8 and 0 <= arg["entry"] < 6 and 0 <= arg["hook"] < 12):
            return INVALID
    except (ValueError, TypeError, RecursionError):
        return INVALID
    return json.dumps(_execute(arg), ensure_ascii=False, sort_keys=True, separators=(",", ":"))
