"""Execute every real AArch64 libc guest entry, including stateful helper callers."""

from functools import cache
import json
import os
from pathlib import Path
import sys


@cache
def _native():
    folder = Path(os.environ.get("FERRITON_TRITON_MODULE_DIR", str(Path(__file__).resolve().parents[1] / "oracle-native")))
    sys.path.insert(0, str(folder))
    directory = os.add_dll_directory(str(folder)) if os.name == "nt" else None
    import triton
    return triton, directory


def _request(request):
    try:
        arg = json.loads(request)
        if not isinstance(arg, dict) or set(arg) != {"base", "memory", "calls", "observe"}: return None
        if type(arg["base"]) is not int or arg["base"] not in (0x4000, 0x8000): return None
        if not isinstance(arg["memory"], list) or len(arg["memory"]) > 16: return None
        for item in arg["memory"]:
            if not isinstance(item, list) or len(item) != 2 or type(item[0]) is not int or not 0x20000 <= item[0] < 0x40000 or type(item[1]) is not str or len(item[1]) > 4096 or len(item[1]) % 2 or any(c not in "0123456789abcdef" for c in item[1]): return None
        if not isinstance(arg["observe"], list) or len(arg["observe"]) > 16: return None
        for item in arg["observe"]:
            if not isinstance(item, list) or len(item) != 2 or type(item[0]) is not int or not 0x20000 <= item[0] < 0x40000 or type(item[1]) is not int or not 0 <= item[1] <= 2048: return None
        if not isinstance(arg["calls"], list) or not 1 <= len(arg["calls"]) <= 16: return None
        for index, call in enumerate(arg["calls"]):
            if not isinstance(call, dict) or set(call) != {"name", "args", "symbolic"} or type(call["name"]) is not str or type(call["symbolic"]) is not bool or not isinstance(call["args"], list) or len(call["args"]) > 8: return None
            for value in call["args"]:
                if type(value) is not str or not value: return None
                if value.startswith("@"):
                    if not value[1:].isascii() or not value[1:].isdigit() or not 0 <= int(value[1:]) < index: return None
                elif not value.isascii() or not value.isdigit() or not 0 <= int(value) < 2**64: return None
        return arg
    except (ValueError, TypeError, RecursionError):
        return None


def scenario(request: str) -> str:
    """Run bounded, explicitly initialized guest calls and return exact observations."""
    arg = _request(request)
    if arg is None: return '"invalid request"'
    t, _ = _native()
    stub = t.STUBS.AARCH64.LIBC
    if any(call["name"] not in stub.symbols for call in arg["calls"]): return '"invalid request"'
    ctx = t.TritonContext(t.ARCH.AARCH64)
    base, image = arg["base"], stub.code
    ctx.setConcreteMemoryAreaValue(base, image, False)
    for address, text in arg["memory"]: ctx.setConcreteMemoryAreaValue(address, bytes.fromhex(text), False)
    results, returns, kept = [], [], []
    for call in arg["calls"]:
        ctx.setConcreteRegisterValue(ctx.registers.sp, 0x38000, False)
        ctx.setConcreteRegisterValue(ctx.registers.x30, 0x1000, False)
        for index, text in enumerate(call["args"]):
            value = returns[int(text[1:])] if text.startswith("@") else int(text)
            ctx.setConcreteRegisterValue(ctx.getRegister("x" + str(index)), value, False)
            ctx.concretizeRegister(ctx.getRegister("x" + str(index)))
        if call["symbolic"]: kept.append(ctx.symbolizeRegister(ctx.registers.x0, "argument"))
        pc, steps, fault, reason = base + stub.symbols[call["name"]], 0, 0, "budget"
        while steps < 8192:
            if pc == 0x1000:
                reason = "return"
                break
            if not base <= pc < base + len(image):
                reason = "outside-image"
                break
            inst = t.Instruction(ctx.getConcreteMemoryAreaValue(pc, 4, False))
            inst.setAddress(pc)
            fault = int(ctx.processing(inst))
            steps += 1
            pc = ctx.getConcreteRegisterValue(ctx.registers.pc, False)
            if fault:
                reason = "fault"
                break
        root = ctx.getRegisterAst(ctx.registers.x0)
        returns.append(ctx.getConcreteRegisterValue(ctx.registers.x0, False))
        results.append(dict(name=call["name"], registers=[str(ctx.getConcreteRegisterValue(ctx.getRegister("x" + str(i)), False)) for i in range(31)], sp=str(ctx.getConcreteRegisterValue(ctx.registers.sp, False)), pc=str(pc), steps=steps, fault=fault, reason=reason, root=[str(root.evaluate()), root.getBitvectorSize(), root.isSymbolized()], paths=len(ctx.getPathConstraints())))
        if reason != "return": break
    actual = ctx.getConcreteMemoryAreaValue(base, len(image), False)
    changed = [[index, byte] for index, byte in enumerate(actual) if byte != image[index]]
    result = dict(calls=results, memory=[[address, ctx.getConcreteMemoryAreaValue(address, size, False).hex()] for address, size in arg["observe"]], image_changes=changed)
    return json.dumps(result, separators=(",", ":"), sort_keys=True)
