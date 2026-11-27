"""Observe current Triton AArch64 MOV lane and extended-ADD regression behavior."""

from functools import cache
import json
from pathlib import Path


ROOT = Path(__file__).resolve().parents[2]
FIXTURES = ROOT / "rust/aarch64-mov-lanes-fixtures"
FIELDS = {"program", "entry", "symbolic", "taint", "sample"}
INVALID = '"invalid request"'
REGISTERS = ("q0", "q1", "x0", "x1", "x8", "x22", "pc")


@cache
def _programs():
    """Read source-derived opcodes and shared initial register inputs."""
    return json.loads((FIXTURES / "programs.json").read_text(encoding="utf-8"))


@cache
def _native():
    """Import the current sibling oracle from its own Python environment."""
    import triton
    wanted = (ROOT.parent / "Triton/.venv/Lib/site-packages").resolve()
    if not Path(triton.__file__).resolve().is_relative_to(wanted):
        raise RuntimeError("Run with the current sibling Triton .venv Python oracle.")
    return triton


def _node(node):
    """Return pointer-independent AST text, value, width and symbolic state."""
    return [str(node), str(node.evaluate()), node.getBitvectorSize(), node.isSymbolized()]


def _instruction(inst):
    """Observe metadata and ordered native effects using exact AST representations."""
    def effects(items, kind):
        return [[str(operand.getId() if kind == "reg" else operand.getValue()),
                 operand.getBitSize(), _node(node)] for operand, node in items]

    return {
        "address": str(inst.getAddress()), "size": inst.getSize(), "type": inst.getType(),
        "text": str(inst), "tainted": inst.isTainted(), "symbolized": inst.isSymbolized(),
        "update_flags": inst.isUpdateFlag(), "writeback": inst.isWriteBack(),
        "reads": effects(inst.getReadRegisters(), "reg"),
        "writes": effects(inst.getWrittenRegisters(), "reg"),
        "loads": [], "stores": [],
        "immediates": effects(inst.getReadImmediates(), "imm"),
        "expressions": [[e.getId(), e.getType(), e.getComment(), e.isTainted(), _node(e.getAst())]
                        for e in inst.getSymbolicExpressions()],
    }


def _execute(ctx, t, inst, entry):
    """Run an owner or callback-scoped instruction/block entry and retain its effects."""
    block = t.BasicBlock([inst])
    if entry in (2, 3, 5):
        ctx.disassembly(block, 0x1000)
        inst = block.getInstructions()[0]
    faults = []

    def run(owner):
        if entry in (1, 4):
            faults.append(owner.processing(block, 0x1000))
        elif entry in (3, 5):
            # Python exposes only the single prepared call; the native block loop
            # has exactly the same one-instruction behavior for these fixtures.
            faults.append(owner.buildSemantics(inst))
        else:
            faults.append(owner.processing(inst) if entry == 0 else owner.buildSemantics(inst))

    if entry in (4, 5):
        def scoped(owner, _register):
            run(owner)
        ctx.addCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, scoped)
        try:
            ctx.getConcreteRegisterValue(ctx.registers.x20)
        finally:
            ctx.removeCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, scoped)
    else:
        run(ctx)
    if entry in (1, 4):
        inst = block.getInstructions()[0]
    return inst, faults


def scenario(request: str) -> str:
    """Execute one validated regression request and return exact JSON observations."""
    try:
        arg = json.loads(request)
        if not isinstance(arg, dict) or arg.keys() != FIELDS:
            return INVALID
        if any(type(arg[key]) is not int for key in FIELDS):
            return INVALID
        if not (0 <= arg["program"] < len(_programs()) and 0 <= arg["entry"] < 6
                and 0 <= arg["symbolic"] < 4 and 0 <= arg["taint"] < 4
                and 0 <= arg["sample"] < 5):
            return INVALID
    except (ValueError, TypeError, RecursionError):
        return INVALID

    t = _native()
    program = _programs()[arg["program"]]
    sample = program["samples"][arg["sample"]]
    ctx = t.TritonContext(t.ARCH.AARCH64)
    for name in REGISTERS:
        ctx.setConcreteRegisterValue(getattr(ctx.registers, name), int(sample[name]), False)
    source = getattr(ctx.registers, program["source"])
    destination = getattr(ctx.registers, program["destination"])
    variables = {}
    for bit, register, alias in ((1, source, "source"), (2, destination, "destination")):
        if arg["symbolic"] & bit and register.getName() not in variables:
            variables[register.getName()] = ctx.symbolizeRegister(register, alias)
        if arg["taint"] & bit:
            ctx.taintRegister(register)
    previous = ctx.getRegisterAst(destination)
    inst = t.Instruction(0x1000, bytes.fromhex(program["code"]))
    error, faults = None, []
    try:
        inst, faults = _execute(ctx, t, inst, arg["entry"])
    except Exception as caught:
        error = str(caught)
    result = ctx.getRegisterAst(destination)
    output = {
        "error": error, "faults": faults,
        "registers": {name: [str(ctx.getConcreteRegisterValue(getattr(ctx.registers, name), False)),
                             ctx.isRegisterTainted(getattr(ctx.registers, name)),
                             _node(ctx.getRegisterAst(getattr(ctx.registers, name)))]
                      for name in REGISTERS},
        "instruction": _instruction(inst), "previous": _node(previous), "reassignments": [],
    }
    if variables:
        for value in program["samples"][:3]:
            for name, variable in variables.items():
                ctx.setConcreteVariableValue(variable, int(value[name]))
            output["reassignments"].append({
                "source": value[program["source"]], "destination": value[program["destination"]],
                "previous": str(previous.evaluate()), "result": _node(result),
            })
    return json.dumps(output, sort_keys=True, separators=(",", ":"))
