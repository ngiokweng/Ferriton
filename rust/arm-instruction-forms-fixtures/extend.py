"""Append source-defined ARM form boundaries, prepared aliases and public callers."""

import itertools
import json
from pathlib import Path
import shutil
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def main():
    """Assemble new input forms, preserve the initial prefix and keep failed encodings visible."""
    initial = HERE / "initial-programs.json"
    if not initial.exists():
        shutil.copyfile(HERE / "programs.json", initial)
        shutil.copyfile(HERE / "recording-seal.json", HERE / "initial-recording-seal.json")
        shutil.copyfile(ROOT / "rust/arm-instruction-forms-unit/cases.jsonl", HERE / "initial-cases.jsonl")
        shutil.copyfile(ROOT / "rust/reference/arm_instruction_forms.py", HERE / "adapter-at-extension.py")
    programs = json.loads(initial.read_text(encoding="utf-8"))
    sys.path[:0] = [str(ROOT / "target/f4f-tools"), str(ROOT / "rust/reference")]
    from keystone import Ks, KS_ARCH_ARM64, KS_ARCH_ARM, KS_MODE_ARM, KS_MODE_THUMB
    from aarch64_dataflow import _native
    t, _directory = _native()
    assemblers = {"aarch64": Ks(KS_ARCH_ARM64, 0), "arm": Ks(KS_ARCH_ARM, KS_MODE_ARM), "thumb": Ks(KS_ARCH_ARM, KS_MODE_THUMB)}
    failures, added = [], set()

    def add(arch, assembly, registers=None, prepared=None):
        """Append one verified encoding or sequence while retaining assembly/tool failures."""
        texts = [assembly] if isinstance(assembly, str) else assembly
        key = (arch, tuple(texts), json.dumps(registers), json.dumps(prepared))
        if key in added:
            return
        added.add(key)
        code, address = [], 0x4000
        try:
            for text in texts:
                binary = bytes(assemblers[arch].asm(text, address)[0])
                if not binary:
                    raise ValueError("No assembled instruction bytes")
                code.append(binary.hex())
                address += len(binary)
            ctx = t.TritonContext(t.ARCH.AARCH64 if arch == "aarch64" else t.ARCH.ARM32)
            ctx.setThumb(arch == "thumb")
            inst = t.Instruction(bytes.fromhex(code[0])); inst.setAddress(0x4000)
            ctx.disassembly(inst)
            row = {"arch": arch, "code": code, "name": "; ".join(texts), "native_id": inst.getType(),
                   "origins": [{"origin": "source-derived-boundary-generator", "assembly": texts}]}
            if registers:
                row["registers"] = {name: str(value) for name, value in registers.items()}
            if prepared:
                row["prepared"] = prepared
            programs.append(row)
        except Exception as error:
            failures.append({"arch": arch, "assembly": texts, "error": str(error)})

    for arch in ("aarch64",):
        for width, limit in (("w", 32), ("x", 64)):
            for kind, shift, amount in itertools.product(("add", "adds", "sub", "subs", "and", "ands", "bic", "bics", "eor", "eon", "orr", "orn"), ("lsl", "lsr", "asr"), (0, 1, limit - 1)):
                add(arch, f"{kind} {width}0, {width}1, {width}2, {shift} #{amount}")
            for kind, amount in itertools.product(("lsl", "lsr", "asr", "ror"), (0, 1, limit - 1, limit, limit + 1, 255)):
                add(arch, f"{kind} {width}0, {width}1, {width}2", {"x2": amount})
            for kind, dst in itertools.product(("adc", "adcs", "sbc", "sbcs", "mul", "mneg", "sdiv", "udiv"), (f"{width}0", f"{width}1", f"{width}zr")):
                add(arch, f"{kind} {dst}, {width}1, {width}2")
            for op, shift in itertools.product(("movz", "movn", "movk"), range(0, limit, 16)):
                add(arch, f"{op} {width}0, #65535, lsl #{shift}")
            for op, lsb, field in itertools.product(("bfi", "bfxil", "sbfx", "ubfx", "sbfiz", "ubfiz"), (0, 1, limit - 1), (1, limit - 1, limit)):
                if lsb + field <= limit:
                    add(arch, f"{op} {width}0, {width}1, #{lsb}, #{field}")
        for op, extend in itertools.product(("add", "adds", "sub", "subs"), ("uxtb", "uxth", "uxtw", "sxtb", "sxth", "sxtw")):
            for shift in (0, 4):
                add(arch, f"{op} x0, x1, w2, {extend} #{shift}")
        for op, width, offset in itertools.product(("ldr", "str"), ("b", "h", "s", "d", "q", "w", "x"), ("", ", #16", ", #-16", ", x2", ", w2, sxtw")):
            add(arch, f"{op} {width}0, [x11{offset}]", {"x2": 1})
        for op, width, offset in itertools.product(("ldr", "str"), ("b", "h", "s", "d", "q", "w", "x"), ("#16", "#-16")):
            add(arch, f"{op} {width}0, [x11, {offset}]!")
            add(arch, f"{op} {width}0, [x11], {offset}")
        for op, width in itertools.product(("ldp", "stp", "ldnp", "stnp"), ("w", "x", "s", "d", "q")):
            add(arch, f"{op} {width}0, {width}1, [x11]")
        for arrangement, lane in (("b", 15), ("h", 7), ("s", 3), ("d", 1)):
            for index in (0, lane):
                add(arch, f"umov {'x' if arrangement == 'd' else 'w'}0, v1.{arrangement}[{index}]")
        for op, arrangement in itertools.product(("add", "sub", "mul", "and", "orr", "eor", "bic", "orn"), ("8b", "16b", "4h", "8h", "2s", "4s", "2d")):
            add(arch, f"{op} v0.{arrangement}, v1.{arrangement}, v2.{arrangement}")
        for op, kind in (("movz", 208), ("movn", 207)):
            for width in ("w", "x"):
                add(arch, f"{op} {width}0, #42", prepared={"type": kind})
        for shift in (0, 16, 32, 48, 7):
            add(arch, "movk x0, #42", prepared={"shift": shift})
        for vas in range(14):
            add(arch, "movi v0.16b, #1", prepared={"vas": vas})
        add(arch, ["ldr x0, [x11]", "adds x2, x0, x1, lsr #31", "str x2, [x11, #16]", "cbnz x2, #0x5000"])
        add(arch, ["ldr q1, [x11]", "umov w0, v1.b[15]", "add x2, x0, x1", "str x2, [x11, #16]"])
        add(arch, "yield")
    for arch in ("arm", "thumb"):
        for op, dst in itertools.product(("add", "adds", "sub", "subs", "adc", "adcs", "sbc", "sbcs", "rsb", "rsbs", "and", "ands", "eor", "eors", "orr", "orrs", "bic", "bics"), ("r0", "r1", "sp", "pc")):
            add(arch, f"{op} {dst}, r1, r2")
        for op, amount in itertools.product(("lsl", "lsls", "lsr", "lsrs", "asr", "asrs", "ror", "rors"), (0, 1, 31, 32, 33, 255, 256)):
            add(arch, f"{op} r0, r1, r2", {"r2": amount})
        for op, shift, amount in itertools.product(("adds", "subs", "ands", "eors", "orrs", "movs"), ("lsl", "lsr", "asr", "ror"), (0, 1, 31, 32)):
            operands = "r0, r1" if op == "movs" else "r0, r1, r2"
            add(arch, f"{op} {operands}, {shift} #{amount}")
        for op, offset in itertools.product(("ldr", "str", "ldrb", "strb", "ldrh", "strh", "ldrsb", "ldrsh"), ("", ", #1", ", #-1", ", r2", ", -r2", ", r2, lsl #1")):
            add(arch, f"{op} r0, [r11{offset}]", {"r2": 1})
        for op in ("ldr", "str", "ldrb", "strb", "ldrh", "strh"):
            add(arch, f"{op} r0, [r11, #-4]!")
            add(arch, f"{op} r0, [r11], #4")
        for op in ("mov", "movs", "add", "adds", "sub", "subs"):
            add(arch, f"{op} r0, pc" + ("" if op.startswith("mov") else ", #4"))
        for op in ("ldm", "stm", "stmib"):
            for regs in ("r0", "r0,r1,r2", "r0,r11,pc"):
                add(arch, f"{op} r11!, {{{regs}}}")
        add(arch, ["ldr r0, [r11]", "adds r2, r0, r1", "str r2, [r11, #16]", "cmp r2, #0"])
    for op, kind in (("addw", 407), ("subw", 418), ("movw", 84), ("nop", 425)):
        add("thumb", f"{op} r0, r1, #1" if op in ("addw", "subw") else ("movw r0, #1" if op == "movw" else "nop"), prepared={"type": kind})
    for flags in (0, 1):
        for op in ("adc", "add", "sub", "sbc", "and", "eor"):
            add("aarch64", f"{op} x0, x1, x2", prepared={"flags": flags})
    (HERE / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    (HERE / "assembly-limits.json").write_text(json.dumps(failures, indent=2) + "\n", encoding="utf-8")
    print(f"Preserved {len(json.loads(initial.read_text()))} programs; appended {len(programs)-len(json.loads(initial.read_text()))}; {len(failures)} assembly limits recorded")


if __name__ == "__main__":
    main()
