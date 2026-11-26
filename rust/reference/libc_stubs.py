"""Observe the complete pinned ARM libc stub image, symbols and executable callers."""

import json
from aarch64_dataflow import _native


def scenario(request: str) -> str:
    """Return exact native stub data or a bounded real AArch64 call observation."""
    try:
        arg = json.loads(request)
        if not isinstance(arg, dict) or set(arg) != {"op", "index", "size", "name", "base", "value", "input", "symbolic"}: return '"invalid request"'
        if any(type(arg[k]) is not int or not 0 <= arg[k] <= 65536 for k in ("index", "size", "value")): return '"invalid request"'
        if any(type(arg[k]) is not str for k in ("op", "name", "base", "input")) or type(arg["symbolic"]) is not bool: return '"invalid request"'
        if not arg["base"].isascii() or not arg["base"].isdigit() or not 0 <= int(arg["base"]) < 2**64: return '"invalid request"'
        data = bytes.fromhex(arg["input"])
        if len(data) > 128 or arg["op"] not in ("catalog", "slice", "lookup", "patch", "run"): return '"invalid request"'
        if arg["op"] == "run" and (arg["name"] not in ("strlen", "memcpy", "memset", "strcmp", "abs", "ffs", "atoi", "toupper") or int(arg["base"]) not in (0x4000, 0x8000) or arg["value"] > 127): return '"invalid request"'
    except (ValueError, TypeError, RecursionError): return '"invalid request"'
    t, _ = _native()
    stub = t.STUBS.AARCH64.LIBC
    code, symbols, base = stub.code, dict(stub.symbols), int(arg["base"])
    if arg["op"] == "catalog":
        result = [len(code), [[name, str(offset)] for name, offset in symbols.items()]]
    elif arg["op"] == "slice":
        result = code[arg["index"]:arg["index"] + arg["size"]].hex()
    elif arg["op"] == "lookup":
        result = None if arg["name"] not in symbols else str((base + symbols[arg["name"]]) % 2**64)
    elif arg["op"] == "patch":
        patched = bytearray(code)
        if arg["index"] < len(patched): patched[arg["index"]] = arg["value"] % 256
        symbols[arg["name"]] = arg["size"]
        result = [bytes(patched[arg["index"]:arg["index"] + 8]).hex(), str(symbols[arg["name"]]), code[arg["index"]:arg["index"] + 8].hex(), [[name, str(offset)] for name, offset in sorted(symbols.items())]]
    else:
        ctx = t.TritonContext(t.ARCH.AARCH64)
        ctx.setConcreteMemoryAreaValue(base, code, False)
        ctx.setConcreteMemoryAreaValue(0x20000, data + b"\0", False)
        ctx.setConcreteMemoryAreaValue(0x21000, b"\x55" * 144, False)
        ctx.setConcreteRegisterValue(ctx.registers.sp, 0x30000, False)
        ctx.setConcreteRegisterValue(ctx.registers.x30, 0x1000, False)
        name = arg["name"]
        args = [0x20000, 0x20000, len(data)]
        if name == "memcpy": args = [0x21000, 0x20000, len(data)]
        if name == "memset": args = [0x21000, arg["value"], len(data)]
        if name in ("abs", "ffs", "toupper"): args = [arg["value"], 0, 0]
        for i, value in enumerate(args): ctx.setConcreteRegisterValue(ctx.getRegister("x" + str(i)), value, False)
        kept = []
        if arg["symbolic"] and name in ("abs", "ffs", "toupper"):
            kept.append(ctx.symbolizeRegister(ctx.registers.x0, "argument"))
        pc, steps, fault = base + symbols[name], 0, 0
        while pc != 0x1000 and steps < 4096:
            inst = t.Instruction(ctx.getConcreteMemoryAreaValue(pc, 4, False))
            inst.setAddress(pc)
            fault = ctx.processing(inst)
            steps += 1
            pc = ctx.getConcreteRegisterValue(ctx.registers.pc, False)
            if fault: break
        root = ctx.getRegisterAst(ctx.registers.x0)
        result = dict(result=str(ctx.getConcreteRegisterValue(ctx.registers.x0, False)), symbolic=str(root.evaluate()), symbolized=root.isSymbolized(), output=ctx.getConcreteMemoryAreaValue(0x21000, 144, False).hex(), pc=str(pc), steps=steps, fault=fault, paths=len(ctx.getPathConstraints()), image=ctx.getConcreteMemoryAreaValue(base, len(code), False) == code)
    return json.dumps(result, separators=(",", ":"), ensure_ascii=False)
