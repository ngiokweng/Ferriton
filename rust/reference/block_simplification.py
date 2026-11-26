"""Observe complete ARM block simplification through the pinned native library."""

from functools import cache
import json
from pathlib import Path
from aarch64_dataflow import _native

INVALID = '"invalid request"'


@cache
def _programs():
    """Return immutable capability input programs."""
    return json.loads((Path(__file__).resolve().parents[1] / "block-simplification-fixtures/programs.json").read_text(encoding="utf-8"))


def _block(block):
    """Observe output values and AST text without uninitialized Thumb metadata."""
    rows = []
    for inst in block.getInstructions():
        rows.append(dict(address=str(inst.getAddress()), opcode=inst.getOpcode().hex(), size=inst.getSize(),
                         type=inst.getType(), disassembly=inst.getDisassembly(),
                         expressions=[[expr.getId(), expr.getType(), expr.getComment(), str(expr.getAst()), str(expr.getAst().evaluate())] for expr in inst.getSymbolicExpressions()],
                         loads=[[str(mem.getAddress()), mem.getSize(), str(node), str(mem.getLeaAst())] for mem, node in inst.getLoadAccess()],
                         stores=[[str(mem.getAddress()), mem.getSize(), str(node), str(mem.getLeaAst())] for mem, node in inst.getStoreAccess()]))
    return rows


def _callbacks(ctx, t, trace, arg, names, arm):
    """Install donor hooks whose native failures are returned by the observer as JSON."""
    fired = False

    def read_register(owner, register):
        nonlocal fired
        trace.append(["read-register", register.getName(), str(owner.getConcreteRegisterValue(register, False))])
        if arg["hook"] == 2 and not fired:
            fired = True
            owner.setConcreteRegisterValue(getattr(owner.registers, names[0]), 99, False)
        if arg["hook"] == 3 and not fired:
            fired = True
            raise RuntimeError("block-read-stop")

    def write_register(owner, register, value):
        trace.append(["write-register", register.getName(), str(value)])

    def read_memory(owner, memory):
        nonlocal fired
        trace.append(["read-memory", str(memory.getAddress()), memory.getSize()])
        if arg["hook"] == 4 and not fired:
            fired = True
            owner.setConcreteRegisterValue(getattr(owner.registers, "r10" if arm else "x10"), 0x1008, False)
        if arg["hook"] == 5 and not fired:
            fired = True
            raise RuntimeError("block-memory-stop")

    def write_memory(owner, memory, value):
        nonlocal fired
        trace.append(["write-memory", str(memory.getAddress()), memory.getSize(), str(value)])
        if arg["hook"] == 6 and not fired:
            fired = True
            raise RuntimeError("block-store-stop")

    def simplify(owner, node):
        trace.append(["unexpected-simplification"])
        return node

    if arg["hook"]:
        for callback, kind in ((read_register, t.CALLBACK.GET_CONCRETE_REGISTER_VALUE), (write_register, t.CALLBACK.SET_CONCRETE_REGISTER_VALUE), (read_memory, t.CALLBACK.GET_CONCRETE_MEMORY_VALUE), (write_memory, t.CALLBACK.SET_CONCRETE_MEMORY_VALUE), (simplify, t.CALLBACK.SYMBOLIC_SIMPLIFICATION)):
            ctx.addCallback(kind, callback)


def scenario(request: str) -> str:
    """Simplify twice, observing exact output, donor callbacks, errors and retained state."""
    try:
        arg = json.loads(request)
        if not isinstance(arg, dict) or set(arg) != {"program", "padding", "seed", "hook"}: return INVALID
        if type(arg["program"]) is not int or not 0 <= arg["program"] < len(_programs()): return INVALID
        if type(arg["padding"]) is not bool: return INVALID
        if type(arg["seed"]) is not int or not 0 <= arg["seed"] < 3: return INVALID
        if type(arg["hook"]) is not int or not 0 <= arg["hook"] < 7: return INVALID
    except (ValueError, TypeError): return INVALID
    t, _ = _native()
    fixture = _programs()[arg["program"]]
    arm = fixture["arch"] == "arm32"
    ctx = t.TritonContext(t.ARCH.ARM32 if arm else t.ARCH.AARCH64)
    ctx.setThumb(fixture.get("thumb", False))
    names = ["r0", "r1", "r2", "r10", "r11", "pc"] if arm else ["x0", "x1", "x2", "x10", "x11", "pc"]
    values = [arg["seed"] + 7, 3, 0, 0x1000, 0x2000, (0, 0x4000, 4)[arg["seed"]]]
    for name, value in zip(names, values): ctx.setConcreteRegisterValue(getattr(ctx.registers, name), value)
    ctx.setConcreteMemoryAreaValue(0x1000, bytes(range(32)))
    ctx.setConcreteMemoryAreaValue(0x2000, bytes(range(32, 64)))
    ctx.symbolizeRegister(getattr(ctx.registers, names[0]), "retained_input")
    ctx.taintRegister(getattr(ctx.registers, names[0]))
    ctx.setMode(t.MODE.CONSTANT_FOLDING, True)
    ctx.setMode(t.MODE.ONLY_ON_SYMBOLIZED, True)
    block = t.BasicBlock([t.Instruction(bytes.fromhex(code)) for code in fixture["code"]])
    trace = []
    _callbacks(ctx, t, trace, arg, names, arm)
    if fixture.get("unconfigured"): ctx = t.TritonContext()
    result = {"outputs": [], "trace": trace}
    for repeat in range(2):
        try: result["outputs"].append({"block": _block(ctx.simplify(block, padding=arg["padding"]))})
        except Exception as error: result["outputs"].append({"error": str(error)})
    result["input"] = _block(block)
    if not fixture.get("unconfigured"):
        result["registers"] = [str(ctx.getConcreteRegisterValue(getattr(ctx.registers, name), False)) for name in names]
        result["memory"] = ctx.getConcreteMemoryAreaValue(0x1000, 32, False).hex() + ctx.getConcreteMemoryAreaValue(0x2000, 32, False).hex()
        result["thumb"] = ctx.isThumb()
        result["symbolic"] = sorted(ctx.getSymbolicExpressions())
        result["tainted"] = ctx.isRegisterTainted(getattr(ctx.registers, names[0]))
    return json.dumps(result, ensure_ascii=False, separators=(",", ":"))
