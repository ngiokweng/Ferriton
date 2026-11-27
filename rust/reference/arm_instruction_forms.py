"""Observe pinned ARM instruction forms with complete effects and shared engine state."""

from functools import cache
import json
from pathlib import Path
import sys

from aarch64_dataflow import _native, _node, SEEDS
from arm32_execution import _instruction

INVALID = '"invalid request"'
FIELDS = {"program", "seed", "mode", "entry", "hook"}


@cache
def _programs():
    """Return source-derived immutable bytecode and prepared-form inputs."""
    return json.loads((Path(__file__).resolve().parents[1] / "arm-instruction-forms-fixtures/programs.json").read_text(encoding="utf-8"))


def _registers(arch):
    """Return all execution register parents and condition flags in fixed initialization order."""
    if arch == "aarch64":
        return [*(f"x{i}" for i in range(31)), *(f"q{i}" for i in range(32)), "sp", "pc", "n", "z", "c", "v"]
    return [*(f"r{i}" for i in range(13)), "sp", "r14", "pc", "n", "z", "c", "v"]


def _initial(name, seed, index, arch):
    """Seed wide arithmetic, flags and safe base addresses without consulting expected outputs."""
    if name in ("n", "z", "c", "v"):
        return (index >> ("n", "z", "c", "v").index(name)) & 1
    if name == "pc":
        return 0x4000
    if name in ("sp", "x10", "x11", "r10", "r11"):
        return 0x1000
    if name.startswith("q"):
        return seed | ((seed ^ 0x0123456789abcdef) << 64)
    return (seed ^ int(name[1:])) & ((1 << (64 if arch == "aarch64" else 32)) - 1)


def _callbacks(ctx, t, hook, trace):
    """Observe callback order and optionally stop at a precise shared execution boundary."""
    fired = False

    def visit(kind, owner, operand, value=None):
        nonlocal fired
        memory = kind in (3, 4)
        key = str(operand.getAddress()) if memory else operand.getId()
        row = [kind, key, operand.getBitSize()]
        if value is not None:
            row.append(str(value))
        trace.append(row)
        if hook == kind + 1 and not fired:
            fired = True
            raise RuntimeError("form-callback-stop-" + str(kind))

    def read_register(owner, reg):
        visit(1, owner, reg)

    def write_register(owner, reg, value):
        visit(2, owner, reg, value)

    def read_memory(owner, mem):
        visit(3, owner, mem)

    def write_memory(owner, mem, value):
        visit(4, owner, mem, value)

    def simplify(owner, root):
        nonlocal fired
        trace.append([5, _node(root)])
        if hook == 6 and not fired:
            fired = True
            raise RuntimeError("form-callback-stop-5")
        if hook == 7 and not fired:
            fired = True
            reg = owner.registers.z
            owner.setConcreteRegisterValue(reg, 1, False)
            owner.taintRegister(reg)
        return root

    if hook:
        for kind, fn in ((t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, read_register),
                         (t.CALLBACK.SET_CONCRETE_REGISTER_VALUE, write_register),
                         (t.CALLBACK.GET_CONCRETE_MEMORY_VALUE, read_memory),
                         (t.CALLBACK.SET_CONCRETE_MEMORY_VALUE, write_memory),
                         (t.CALLBACK.SYMBOLIC_SIMPLIFICATION, simplify)):
            ctx.addCallback(kind, fn)


def _run(owner, t, program, arg, insts, trace, faults):
    """Execute one sequence through the public instruction, block or prepared entry point."""
    block = t.BasicBlock(insts)
    items = insts
    try:
        if arg["entry"] in (2, 3, 5):
            owner.disassembly(block, 0x4000)
            items = block.getInstructions()
            if "prepared" in program:
                sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "arm-instruction-forms-fixtures/native-build/Release"))
                import _arm_instruction_forms_oracle as oracle
                patch = program["prepared"]
                for inst in items:
                    oracle.prepare(inst, patch.get("type", 0), patch.get("flags", 2),
                                   patch.get("shift", -1), patch.get("vas", -1), patch.get("lane", -1))
                    for change in patch.get("operands", []):
                        replacement = None
                        if "register" in change:
                            replacement = getattr(owner.registers, change["register"])
                        elif "immediate" in change:
                            replacement = t.Immediate(change["immediate"], change["size"])
                        elif "memory" in change:
                            replacement = t.MemoryAccess(change["memory"], change["size"])
                        oracle.amend(inst, change["index"], replacement, change.get("vas", -1),
                                     change.get("shift_type", -1), -1)
                    if "condition" in patch:
                        oracle.amend(inst, 0, None, -1, -1, patch["condition"])
        if arg["entry"] in (1, 4):
            faults.append(owner.processing(block, 0x4000))
        elif arg["entry"] in (3, 5):
            for index, inst in enumerate(items):
                fault = owner.buildSemantics(inst)
                if fault:
                    faults.append(fault)
                    return
                if inst.isControlFlow() and index + 1 < len(items):
                    raise RuntimeError("IrBuilder::buildSemantics(): Do not add instructions in a block after a branch instruction.")
            faults.append(0)
        else:
            for inst in items:
                fault = owner.processing(inst) if arg["entry"] == 0 else owner.buildSemantics(inst)
                faults.append(fault)
                if fault or inst.isControlFlow():
                    break
    finally:
        if arg["entry"] in (1, 4):
            items = block.getInstructions()
        trace.extend(_instruction(inst) for inst in items)


def _execute(arg):
    """Return exact native state, effects, ASTs, taint and paths after success or a defined error."""
    t, _directory = _native()
    program = _programs()[arg["program"]]
    arch, mode = program["arch"], arg["mode"]
    ctx = t.TritonContext(t.ARCH.AARCH64 if arch == "aarch64" else t.ARCH.ARM32)
    ctx.setThumb(arch == "thumb")
    for name, enabled in (("ONLY_ON_SYMBOLIZED", mode == 3), ("ONLY_ON_TAINTED", mode == 4),
                          ("PC_TRACKING_SYMBOLIC", mode != 5), ("AST_OPTIMIZATIONS", mode == 6),
                          ("ALIGNED_MEMORY", mode == 7)):
        ctx.setMode(getattr(t.MODE, name), enabled)
    names = _registers(arch)
    seed = SEEDS[arg["seed"]]
    for name in names:
        value = _initial(name, seed, arg["seed"], arch)
        if name in program.get("registers", {}):
            value = int(program["registers"][name])
        ctx.setConcreteRegisterValue(getattr(ctx.registers, name), value, False)
    ctx.setConcreteMemoryAreaValue(0xff0, bytes((i * 37 + arg["seed"] * 17 + 128) & 255 for i in range(160)), False)
    symbolized = ["x1", "x11", "q1", "c", "z"] if arch == "aarch64" else ["r1", "r11", "c", "z"]
    if mode not in (0, 5):
        for name in symbolized:
            ctx.symbolizeRegister(getattr(ctx.registers, name), name)
        ctx.symbolizeMemory(t.MemoryAccess(0x1000, 8), "memory")
    if mode in (2, 4, 7):
        for name in symbolized:
            ctx.taintRegister(getattr(ctx.registers, name))
        ctx.taintMemory(t.MemoryAccess(0x1000, 8))
    insts, offset = [], 0
    for code in program["code"]:
        inst = t.Instruction(bytes.fromhex(code))
        inst.setAddress(0x4000 + offset)
        inst.setThreadId(arg["seed"])
        insts.append(inst)
        offset += len(bytes.fromhex(code))
    instructions, callbacks, faults, error = [], [], [], None
    _callbacks(ctx, t, arg["hook"], callbacks)
    try:
        if arg["entry"] in (4, 5):
            def scoped(owner, _register):
                _run(owner, t, program, arg, insts, instructions, faults)
            ctx.addCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, scoped)
            ctx.getConcreteRegisterValue(ctx.registers.x20 if arch == "aarch64" else ctx.registers.r12)
            ctx.removeCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, scoped)
        else:
            _run(ctx, t, program, arg, insts, instructions, faults)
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
    return {"faults": faults, "error": error, "instructions": instructions, "callbacks": callbacks,
            "registers": registers, "paths": paths, "predicate": _node(ctx.getPathPredicate()), "thumb": ctx.isThumb(),
            "memory": ctx.getConcreteMemoryAreaValue(0xff0, 160, False).hex(),
            "tainted_memory": sorted(ctx.getTaintedMemory()),
            "symbolic_memory": [[str(a), e.getId(), _node(e.getAst()), e.isTainted()] for a, e in sorted(ctx.getSymbolicMemory().items())]}


def scenario(request: str) -> str:
    """Observe a bounded form request; return JSON text or the invalid-input sentinel."""
    try:
        arg = json.loads(request)
        if not isinstance(arg, dict) or arg.keys() != FIELDS or any(type(arg[k]) is not int for k in FIELDS):
            return INVALID
        if not (0 <= arg["program"] < len(_programs()) and 0 <= arg["seed"] < 8
                and 0 <= arg["mode"] < 8 and 0 <= arg["entry"] < 6 and 0 <= arg["hook"] < 8):
            return INVALID
    except (ValueError, TypeError, RecursionError):
        return INVALID
    return json.dumps(_execute(arg), ensure_ascii=False, sort_keys=True, separators=(",", ":"))
