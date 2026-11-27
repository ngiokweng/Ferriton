"""Data adapter to Triton's actual ARM32 API; contains no CPU implementation.

Large integers cross the characterization boundary as hex strings. Canonical JSON
is only a transport: every field is read from the original, including exceptions.
"""
import json
import sys
from pathlib import Path
_native = Path(__file__).resolve().parents[1] / "oracle-native"
sys.path.insert(0, str(_native))
import triton
assert Path(triton.__file__).parent == _native, "exact-source Triton oracle must be built first"
from triton import ARCH, CALLBACK, Instruction, MemoryAccess, OPERAND, TritonContext


def _reg(ctx, operand):
    bitvector = operand.getBitvector()
    return {
        "id": operand.getId(), "name": operand.getName(),
        "parent": ctx.getParentRegister(operand).getId() if operand.getId() else 0,
        "bits": operand.getBitSize(), "size": operand.getSize(),
        "high": bitvector.getHigh(), "low": bitvector.getLow(),
        "mutable": operand.isMutable(), "shift": operand.getShiftType(),
        "shift_value": operand.getShiftImmediate(),
        "shift_register": operand.getShiftRegister(),
        "extend": operand.getExtendType(), "extend_size": operand.getExtendSize(),
        "vas": operand.getVASType(),
    }


def _imm(operand):
    return {"value": hex(operand.getValue()), "size": operand.getSize(),
            "bits": operand.getBitSize(), "shift": operand.getShiftType(),
            "shift_value": operand.getShiftImmediate(),
            "shift_register": operand.getShiftRegister()}


def _decode(ctx, op):
    inst = Instruction(bytes.fromhex(op["code"]))
    inst.setAddress(int(op.get("address", "0"), 0))
    ctx.disassembly(inst)
    operands = []
    for operand in inst.getOperands():
        if operand.getType() == OPERAND.REG:
            operands.append({"reg": _reg(ctx, operand)})
        elif operand.getType() == OPERAND.IMM:
            operands.append({"imm": _imm(operand)})
        else:
            operands.append({"mem": {
                "address": hex(operand.getAddress()), "bits": operand.getBitSize(),
                "size": operand.getSize(),
                "base": _reg(ctx, operand.getBaseRegister()),
                "index": _reg(ctx, operand.getIndexRegister()),
                "segment": _reg(ctx, operand.getSegmentRegister()),
                "disp": _imm(operand.getDisplacement()),
                "scale": _imm(operand.getScale()),
            }})
    return {"address": hex(inst.getAddress()), "next": hex(inst.getNextAddress()),
            "code": inst.getOpcode().hex(), "size": inst.getSize(),
            "disassembly": inst.getDisassembly(), "type": inst.getType(),
            "condition": inst.getCodeCondition(), "writeback": inst.isWriteBack(),
            "update_flags": inst.isUpdateFlag(), "branch": inst.isBranch(),
            "control_flow": inst.isControlFlow(), "thumb": inst.isThumb(), "operands": operands}


def scenario(request: str) -> str:
    """Replay a sequence on a fresh original CPU and return all observable results."""
    try:
        ops = json.loads(request)["ops"]
        if not isinstance(ops, list):
            return '"invalid request"'
    except (ValueError, KeyError, TypeError):
        return '"invalid request"'
    ctx = TritonContext(ARCH.ARM32)
    results = []
    events = []
    for op in ops:
        try:
            action = op.get("op")
            if action == "info":
                result = {"gpr_bits": ctx.getGprBitSize(), "gpr_size": ctx.getGprSize(),
                          "thumb": ctx.isThumb(),
                          "registers": [_reg(ctx, r) for r in sorted(ctx.getAllRegisters(), key=lambda r: r.getId())],
                          "parents": sorted(r.getId() for r in ctx.getParentRegisters())}
            elif action == "reg":
                result = _reg(ctx, ctx.getRegister(op["name"]))
            elif action == "write":
                ctx.setConcreteRegisterValue(ctx.getRegister(op["name"]), int(op["value"], 0))
                result = None
            elif action == "read":
                result = hex(ctx.getConcreteRegisterValue(ctx.getRegister(op["name"])))
            elif action == "overlap":
                result = ctx.getRegister(op["a"]).isOverlapWith(ctx.getRegister(op["b"]))
            elif action == "decode":
                result = _decode(ctx, op)
            elif action == "mem_write":
                ctx.setConcreteMemoryAreaValue(int(op["address"], 0), bytes.fromhex(op["data"]))
                result = None
            elif action == "mem_value_write":
                ctx.setConcreteMemoryValue(MemoryAccess(int(op["address"], 0), op["size"]), int(op["value"], 0))
                result = None
            elif action == "mem_read":
                result = ctx.getConcreteMemoryAreaValue(int(op["address"], 0), op["size"]).hex()
            elif action == "mem_value":
                result = hex(ctx.getConcreteMemoryValue(MemoryAccess(int(op["address"], 0), op["size"])))
            elif action == "mem_defined":
                result = ctx.isConcreteMemoryValueDefined(int(op["address"], 0), op["size"])
            elif action == "mem_clear":
                ctx.clearConcreteMemoryValue(int(op["address"], 0), op["size"])
                result = None
            elif action == "thumb":
                ctx.setThumb(op["value"])
                result = ctx.isThumb()
            elif action == "reset":
                ctx.reset()
                result = None
            elif action == "callbacks":
                def read_reg(_ctx, reg):
                    events.append(["read_reg", reg.getId()])
                def write_reg(_ctx, reg, value):
                    events.append(["write_reg", reg.getId(), hex(value)])
                def read_mem(_ctx, mem):
                    events.append(["read_mem", hex(mem.getAddress()), mem.getSize()])
                def write_mem(_ctx, mem, value):
                    events.append(["write_mem", hex(mem.getAddress()), mem.getSize(), hex(value)])
                ctx.addCallback(CALLBACK.GET_CONCRETE_REGISTER_VALUE, read_reg)
                ctx.addCallback(CALLBACK.SET_CONCRETE_REGISTER_VALUE, write_reg)
                ctx.addCallback(CALLBACK.GET_CONCRETE_MEMORY_VALUE, read_mem)
                ctx.addCallback(CALLBACK.SET_CONCRETE_MEMORY_VALUE, write_mem)
                result = None
            elif action == "exclusive":
                ctx.setMemoryExclusiveTag(MemoryAccess(int(op["address"], 0), op["size"]), op.get("tag", True))
                result = None
            elif action == "is_exclusive":
                result = ctx.isMemoryExclusive(MemoryAccess(int(op["address"], 0), op["size"]))
            elif action == "events":
                result = events.copy()
            else:
                result = "unknown operation"
            results.append(result)
        except Exception as error:
            results.append({"error": str(error)})
    return json.dumps(results, sort_keys=True, separators=(",", ":"))
