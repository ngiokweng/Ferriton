"""Observe effective-address and ARM memory-instruction behavior in pinned Triton."""

import hashlib
import json
from pathlib import Path
import sys

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
NATIVE = REPO / "rust/oracle-native/triton-507-build/src/libtriton/Release"
PIN = "0ff0315021c416995e169334b25eb84f818caaeb"
PICKLE = NATIVE / "triton.pyd"
PICKLE_SHA256 = "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
sys.path.insert(0, str(NATIVE))
try:
    import triton
    from triton import ARCH, AST_REPRESENTATION, CPUSIZE, Instruction, Immediate, MemoryAccess, MODE, OPERAND, TritonContext
finally:
    sys.path.remove(str(NATIVE))

assert Path(triton.__file__).resolve() == PICKLE.resolve()
assert hashlib.sha256(PICKLE.read_bytes()).hexdigest() == PICKLE_SHA256


def number(value):
    return int(value, 0) if isinstance(value, str) else value


def node(value):
    return {
        "kind": value.getType(), "width": value.getBitvectorSize(),
        "array": value.isArray(), "logical": value.isLogical(),
        "symbolized": value.isSymbolized(), "value": hex(value.evaluate()),
        "hash": hex(value.getHash()), "level": value.getLevel(), "text": str(value),
    }


def expression(value):
    origin = value.getOrigin()
    return {
        "id": value.getId(), "kind": value.getType(), "comment": value.getComment(),
        "origin": [origin.getAddress(), origin.getSize()] if value.isMemory() else None,
        "ast": node(value.getAst()),
    }


def register(value):
    return {"id": value.getId(), "name": value.getName(), "bits": value.getBitSize(),
            "size": value.getSize(), "mutable": value.isMutable()}


def immediate(value):
    return {"value": hex(value.getValue()), "bits": value.getBitSize(), "size": value.getSize()}


def memory(value):
    lea = value.getLeaAst()
    return {
        "address": hex(value.getAddress()), "size": value.getSize(),
        "bits": value.getBitSize(), "base": register(value.getBaseRegister()),
        "index": register(value.getIndexRegister()),
        "segment": register(value.getSegmentRegister()),
        "displacement": immediate(value.getDisplacement()),
        "scale": immediate(value.getScale()), "lea": None if lea is None else node(lea),
    }


def pairs(items, key):
    return [[key(left), node(right)] for left, right in items]


def instruction_state(inst, result):
    operands = []
    for operand in inst.getOperands():
        if operand.getType() == OPERAND.MEM:
            operands.append({"memory": memory(operand)})
        elif operand.getType() == OPERAND.REG:
            operands.append({"register": register(operand)})
        else:
            operands.append({"type": operand.getType(), "text": str(operand)})
    return {
        "result": result, "address": hex(inst.getAddress()), "next": hex(inst.getNextAddress()),
        "disassembly": inst.getDisassembly(), "type": inst.getType(),
        "condition": inst.getCodeCondition(), "writeback": inst.isWriteBack(),
        "thumb": inst.isThumb(), "operands": operands,
        "reads": pairs(inst.getReadRegisters(), register),
        "writes": pairs(inst.getWrittenRegisters(), register),
        "loads": pairs(inst.getLoadAccess(), memory),
        "stores": pairs(inst.getStoreAccess(), memory),
        "expressions": [expression(value) for value in inst.getSymbolicExpressions()],
    }


def snapshot(ctx):
    return {
        "symbolic_memory": [[address, expression(value)]
                            for address, value in sorted(ctx.getSymbolicMemory().items())],
        "symbolic_registers": [[identifier, expression(value)]
                               for identifier, value in sorted(ctx.getSymbolicRegisters().items())],
        "expression_ids": sorted(ctx.getSymbolicExpressions()),
    }


def observe(data):
    architecture = {"arm32": ARCH.ARM32, "aarch64": ARCH.AARCH64}[data["arch"]]
    ctx = TritonContext(architecture)
    memories, variables = {}, {}
    rows = []
    for op in data["ops"]:
        try:
            action = op["op"]
            result = None
            if action == "write_reg":
                ctx.setConcreteRegisterValue(ctx.getRegister(op["name"]), number(op["value"]))
            elif action == "read_reg":
                result = hex(ctx.getConcreteRegisterValue(ctx.getRegister(op["name"])))
            elif action == "symbolize_reg":
                value = ctx.symbolizeRegister(ctx.getRegister(op["name"]), op.get("alias", ""))
                variables[op.get("as_", op.get("as"))] = value
                result = {"id": value.getId(), "name": value.getName(), "kind": value.getType(),
                          "origin": value.getOrigin(), "width": value.getBitSize(),
                          "alias": value.getAlias(), "value": hex(ctx.getConcreteVariableValue(value))}
            elif action == "set_var":
                ctx.setConcreteVariableValue(variables[op["var"]], number(op["value"]))
            elif action == "mode":
                mode = getattr(MODE, op["name"])
                if mode not in (MODE.MEMORY_ARRAY, MODE.SYMBOLIZE_LOAD, MODE.SYMBOLIZE_STORE,
                                MODE.ALIGNED_MEMORY, MODE.ONLY_ON_SYMBOLIZED, MODE.AST_OPTIMIZATIONS):
                    raise ValueError("mode out of scope")
                ctx.setMode(mode, op["enable"])
            elif action == "write_area":
                ctx.setConcreteMemoryAreaValue(number(op["addr"]), bytes.fromhex(op["data"]))
            elif action == "new_mem":
                value = MemoryAccess(number(op["addr"]), op["size"])
                if op.get("base"):
                    value.setBaseRegister(ctx.getRegister(op["base"]))
                if op.get("index"):
                    value.setIndexRegister(ctx.getRegister(op["index"]))
                if "displacement" in op:
                    value.setDisplacement(Immediate(number(op["displacement"]), CPUSIZE.DWORD))
                if "scale" in op:
                    value.setScale(Immediate(number(op["scale"]), CPUSIZE.DWORD))
                memories[op["key"]] = value
            elif action == "init_lea":
                value = memories[op["memory"]]
                ctx.initLeaAst(value)
                result = memory(value)
            elif action == "memory_state":
                result = memory(memories[op["memory"]])
            elif action == "memory_ast":
                result = node(ctx.getMemoryAst(memories[op["memory"]]))
            elif action == "process":
                inst = Instruction(bytes.fromhex(op["code"]))
                inst.setAddress(number(op.get("address", "0")))
                result = instruction_state(inst, ctx.processing(inst))
            elif action == "snapshot":
                result = snapshot(ctx)
            elif action == "represent":
                ctx.setAstRepresentationMode(getattr(AST_REPRESENTATION, op["name"]))
            else:
                raise ValueError("unknown operation")
            rows.append({"ok": result})
        except Exception as error:
            rows.append({"error": str(error)})
    return rows


def scenario(request):
    try:
        data = json.loads(request)
        if (type(data) is not dict or data.get("arch") not in ("arm32", "aarch64")
                or type(data.get("ops")) is not list or len(data["ops"]) > 256
                or any(type(op) is not dict for op in data["ops"])):
            return '"invalid request"'
        return json.dumps(observe(data), ensure_ascii=False, sort_keys=True, separators=(",", ":"))
    except (ValueError, TypeError, KeyError, AttributeError, OverflowError, RecursionError):
        return '"invalid request"'

