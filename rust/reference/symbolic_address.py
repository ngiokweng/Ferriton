"""Observe direct ARM LEA and symbolic array-load behavior in pinned Triton."""

import hashlib
import json
from pathlib import Path
import sys

_native = Path(__file__).resolve().parents[1] / "oracle-native/triton-507-build/src/libtriton/Release"
_binary = _native / "triton.pyd"
_sha256 = "1be976a3ebda552e0afdf56a2e632f75303bc0ca430ba0dd1cf1e49f062a2044"
assert hashlib.sha256(_binary.read_bytes()).hexdigest() == _sha256
sys.path.insert(0, str(_native))
try:
    import triton
    from triton import CPUSIZE, Immediate, MemoryAccess
finally:
    sys.path.remove(str(_native))
assert Path(triton.__file__).resolve() == _binary


def _number(value):
    return int(value, 0) if isinstance(value, str) else value


def _node(value):
    return {
        "kind": value.getType(), "width": value.getBitvectorSize(),
        "array": value.isArray(), "logical": value.isLogical(),
        "symbolized": value.isSymbolized(), "value": hex(value.evaluate()),
        "hash": hex(value.getHash()), "level": value.getLevel(), "text": str(value),
    }


def _register(value):
    return {
        "id": value.getId(), "name": value.getName(), "bits": value.getBitSize(),
        "size": value.getSize(), "mutable": value.isMutable(),
    }


def _immediate(value):
    return {"value": hex(value.getValue()), "bits": value.getBitSize(), "size": value.getSize()}


def _memory(value):
    lea = value.getLeaAst()
    return {
        "address": hex(value.getAddress()), "size": value.getSize(),
        "bits": value.getBitSize(), "base": _register(value.getBaseRegister()),
        "index": _register(value.getIndexRegister()),
        "segment": _register(value.getSegmentRegister()),
        "displacement": _immediate(value.getDisplacement()),
        "scale": _immediate(value.getScale()), "lea": None if lea is None else _node(lea),
    }


def _observe(data):
    architecture = {"arm32": triton.ARCH.ARM32, "aarch64": triton.ARCH.AARCH64}[data["arch"]]
    context = triton.TritonContext(architecture)
    memories, variables = {}, {}
    rows = []
    for op in data["ops"]:
        try:
            action = op["op"]
            result = None
            if action == "write_reg":
                context.setConcreteRegisterValue(
                    context.getRegister(op["name"]), _number(op["value"]))
            elif action == "symbolize_reg":
                variable = context.symbolizeRegister(
                    context.getRegister(op["name"]), op.get("alias", ""))
                variables[op.get("as_", op.get("as"))] = variable
                result = {
                    "id": variable.getId(), "name": variable.getName(),
                    "kind": variable.getType(), "origin": variable.getOrigin(),
                    "width": variable.getBitSize(), "alias": variable.getAlias(),
                    "value": hex(context.getConcreteVariableValue(variable)),
                }
            elif action == "set_var":
                context.setConcreteVariableValue(variables[op["var"]], _number(op["value"]))
            elif action == "mode":
                mode = getattr(triton.MODE, op["name"])
                if mode not in (triton.MODE.MEMORY_ARRAY, triton.MODE.SYMBOLIZE_LOAD):
                    raise ValueError("mode out of scope")
                context.setMode(mode, op["enable"])
            elif action == "write_area":
                context.setConcreteMemoryAreaValue(
                    _number(op["addr"]), bytes.fromhex(op["data"]))
            elif action == "new_mem":
                memory = MemoryAccess(_number(op["addr"]), op["size"])
                if op.get("base"):
                    memory.setBaseRegister(context.getRegister(op["base"]))
                if op.get("index"):
                    memory.setIndexRegister(context.getRegister(op["index"]))
                if "displacement" in op:
                    memory.setDisplacement(
                        Immediate(_number(op["displacement"]), CPUSIZE.DWORD))
                if "scale" in op:
                    memory.setScale(Immediate(_number(op["scale"]), CPUSIZE.DWORD))
                memories[op["key"]] = memory
            elif action == "init_lea":
                memory = memories[op["memory"]]
                context.initLeaAst(memory)
                result = _memory(memory)
            elif action == "memory_state":
                result = _memory(memories[op["memory"]])
            elif action == "memory_ast":
                result = _node(context.getMemoryAst(memories[op["memory"]]))
            else:
                raise ValueError("unknown operation")
            rows.append({"ok": result})
        except Exception as error:
            rows.append({"error": str(error)})
    return rows


def scenario(request: str) -> str:
    """Capture a direct LEA and symbolic array-load sequence."""
    try:
        data = json.loads(request)
        if (type(data) is not dict or data.get("arch") not in ("arm32", "aarch64")
                or type(data.get("ops")) is not list or len(data["ops"]) > 256
                or any(type(op) is not dict for op in data["ops"])):
            return '"invalid request"'
        return json.dumps(_observe(data), ensure_ascii=False, sort_keys=True,
                          separators=(",", ":"))
    except (ValueError, TypeError, KeyError, AttributeError, OverflowError, RecursionError):
        return '"invalid request"'
