"""Characterize complete AArch64 data-flow programs against pinned Triton."""

from functools import cache
import json
import os
from pathlib import Path
import sys

INVALID = '"invalid request"'
ROOT = Path(__file__).resolve().parents[1]
FIELDS = {"program", "seed", "modes", "entry", "hook"}
SEEDS = (0, 1, 0x7fffffff, 0x80000000, 0xffffffff, 0x7fffffffffffffff,
         0x8000000000000000, 0xffffffffffffffff)


@cache
def _native():
    """Load the pinned, solver-free native build and retain its DLL directory."""
    folder = ROOT / "oracle-native"
    sys.path.insert(0, str(folder))
    directory = os.add_dll_directory(str(folder))
    import triton
    return triton, directory


@cache
def _programs():
    """Return frozen bytecode fixtures, shared as input data with Rust."""
    return json.loads((ROOT / "aarch64-dataflow-fixtures/programs.json").read_text(encoding="utf-8"))


def _node(node):
    """Serialize observable AST behavior without relying on pointer identities."""
    return [str(node), str(node.evaluate()), node.getBitvectorSize(), node.isSymbolized()]


def _instruction(inst):
    """Observe live instruction effects, expression ownership and native metadata."""
    def effects(items, kind):
        result = []
        for operand, node in items:
            key = operand.getId() if kind == "reg" else (operand.getAddress() if kind == "mem" else operand.getValue())
            result.append([str(key), operand.getBitSize(), _node(node)])
        return result
    return {
        "address": str(inst.getAddress()), "size": inst.getSize(), "type": inst.getType(),
        "text": str(inst), "tainted": inst.isTainted(), "symbolized": inst.isSymbolized(),
        "update_flags": inst.isUpdateFlag(), "writeback": inst.isWriteBack(),
        "reads": effects(inst.getReadRegisters(), "reg"),
        "writes": effects(inst.getWrittenRegisters(), "reg"),
        "loads": effects(inst.getLoadAccess(), "mem"),
        "stores": effects(inst.getStoreAccess(), "mem"),
        "immediates": effects(inst.getReadImmediates(), "imm"),
        "expressions": [[e.getId(), e.getType(), e.getComment(), e.isTainted(), _node(e.getAst())]
                        for e in inst.getSymbolicExpressions()],
    }


def _callbacks(ctx, t, trace, faults, arg):
    """Install native callbacks; their failures are caught by the scenario boundary."""
    fired = False

    def read_register(owner, register):
        nonlocal fired
        trace.append(["read-register", register.getId(), str(owner.getConcreteRegisterValue(register, False))])
        if arg["hook"] == 2 and not fired:
            fired = True
            raise RuntimeError("dataflow-read-stop")

    def write_register(owner, register, value):
        nonlocal fired
        trace.append(["write-register", register.getId(), str(value)])
        if arg["hook"] == 3 and register.getName() != "pc" and not fired:
            fired = True
            raise RuntimeError("dataflow-write-stop")

    def read_memory(owner, memory):
        trace.append(["read-memory", str(memory.getAddress()), memory.getSize()])

    def write_memory(owner, memory, value):
        nonlocal fired
        trace.append(["write-memory", str(memory.getAddress()), memory.getSize(), str(value)])
        if arg["hook"] == 4 and not fired:
            fired = True
            raise RuntimeError("dataflow-store-stop")

    def simplify(owner, node):
        nonlocal fired
        trace.append(["simplify", *_node(node)])
        if arg["hook"] == 5 and not fired:
            fired = True
            raise RuntimeError("dataflow-simplify-stop")
        if arg["hook"] == 6 and not fired:
            fired = True
            nested = t.Instruction(bytes.fromhex("1f2003d5"))
            nested.setAddress(0x8000)
            faults.append(owner.processing(nested))
            trace.append(["nested", _instruction(nested)])
        return node

    if arg["hook"]:
        for callback, kind in ((read_register, t.CALLBACK.GET_CONCRETE_REGISTER_VALUE),
                               (write_register, t.CALLBACK.SET_CONCRETE_REGISTER_VALUE),
                               (read_memory, t.CALLBACK.GET_CONCRETE_MEMORY_VALUE),
                               (write_memory, t.CALLBACK.SET_CONCRETE_MEMORY_VALUE),
                               (simplify, t.CALLBACK.SYMBOLIC_SIMPLIFICATION)):
            ctx.addCallback(kind, callback)


def _execute(owner, arg, instructions, block, faults):
    if arg["entry"] in (1, 4):
        faults.append(owner.processing(block, 0x4000))
    elif arg["entry"] in (3, 5):
        # Python exposes only the single-instruction prepared entry. Preserve
        # the native IrBuilder block loop (irBuilder.cpp:113-130) explicitly.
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
            if fault:
                break


def scenario(request: str) -> str:
    """Run one validated program; return exact ordered observations as JSON text."""
    try:
        arg = json.loads(request)
        if not isinstance(arg, dict) or arg.keys() != FIELDS:
            return INVALID
        if any(type(arg[key]) is not int for key in FIELDS):
            return INVALID
        if not (0 <= arg["program"] < len(_programs()) and 0 <= arg["seed"] < len(SEEDS)
                and 0 <= arg["modes"] < 8 and 0 <= arg["entry"] < 6 and 0 <= arg["hook"] < 7):
            return INVALID
    except (ValueError, TypeError, RecursionError):
        return INVALID
    t, _directory = _native()
    ctx = t.TritonContext(t.ARCH.AARCH64)
    seed = SEEDS[arg["seed"]]
    mode = arg["modes"]
    for name, enabled in (("ONLY_ON_SYMBOLIZED", mode == 3), ("ONLY_ON_TAINTED", mode == 4),
                          ("ALIGNED_MEMORY", mode == 5), ("MEMORY_ARRAY", mode == 6),
                          ("TAINT_THROUGH_POINTERS", mode == 7)):
        ctx.setMode(getattr(t.MODE, name), enabled)
    for name, value in (("x0", seed), ("x1", seed ^ 1), ("x2", seed), ("x3", 3),
                        ("x10", 0x1000), ("x11", 0x1020), ("sp", 0x1040), ("pc", 0x4000),
                        ("n", 1), ("z", 0), ("c", 1), ("v", 0)):
        ctx.setConcreteRegisterValue(getattr(ctx.registers, name), value, False)
    ctx.setConcreteMemoryAreaValue(0x0ff0, bytes((seed + i) & 255 for i in range(128)), False)
    if mode in (1, 2, 3, 4, 5, 6, 7):
        ctx.symbolizeRegister(ctx.registers.x1, "input")
        ctx.symbolizeMemory(t.MemoryAccess(0x1000, 8), "memory")
    if mode in (2, 4, 7):
        ctx.taintRegister(ctx.registers.x1)
        ctx.taintMemory(t.MemoryAccess(0x1000, 8))
    if mode == 7:
        ctx.taintRegister(ctx.registers.x10)
    instructions = []
    for i, code in enumerate(_programs()[arg["program"]]["code"]):
        inst = t.Instruction(bytes.fromhex(code))
        inst.setAddress(0x4000 + i * 4)
        instructions.append(inst)
    block = t.BasicBlock(instructions)
    preparation_error = None
    if arg["entry"] in (2, 3, 5):
        try:
            ctx.disassembly(block, 0x4000)
        except Exception as caught:
            preparation_error = str(caught)
        instructions = block.getInstructions()
    trace, faults = [], []
    error = None
    _callbacks(ctx, t, trace, faults, arg)


    try:
        if preparation_error is not None:
            error = preparation_error
        elif arg["entry"] in (4, 5):
            def scoped(owner, _register):
                _execute(owner, arg, instructions, block, faults)
            ctx.addCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, scoped)
            ctx.getConcreteRegisterValue(ctx.registers.x20)
            ctx.removeCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, scoped)
        else:
            _execute(ctx, arg, instructions, block, faults)
    except Exception as caught:
        error = str(caught)
    if arg["entry"] in (1, 4):
        instructions = block.getInstructions()
    registers = {}
    for name in ("x0", "x1", "x2", "x3", "x10", "x11", "sp", "pc", "n", "z", "c", "v"):
        reg = getattr(ctx.registers, name)
        expr = ctx.getSymbolicRegister(reg)
        registers[name] = [str(ctx.getConcreteRegisterValue(reg, False)), ctx.isRegisterTainted(reg),
                           None if expr is None else [expr.getId(), _node(expr.getAst()), expr.isTainted()]]
    result = {"faults": faults, "error": error, "trace": trace, "registers": registers,
              "memory": ctx.getConcreteMemoryAreaValue(0x0ff0, 128, False).hex(),
              "tainted_memory": sorted(ctx.getTaintedMemory()),
              "instructions": [_instruction(inst) for inst in instructions],
              "paths": len(ctx.getPathConstraints())}
    return json.dumps(result, ensure_ascii=False, sort_keys=True, separators=(",", ":"))
