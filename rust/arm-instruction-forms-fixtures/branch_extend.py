"""Append executable witnesses for remaining native instruction-form branches."""

import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent


def main():
    """Assemble immutable supplemental forms from the preserved pre-extension prefix."""
    before = ROOT / "rust/arm-instruction-forms-integration/before-branch-extension"
    programs = json.loads((before / "rust/arm-instruction-forms-fixtures/programs.json").read_text())
    sys.path[:0] = [str(ROOT / "target/f4f-tools"), str(ROOT / "rust/reference")]
    from keystone import Ks, KS_ARCH_ARM64, KS_ARCH_ARM, KS_MODE_ARM, KS_MODE_THUMB
    from aarch64_dataflow import _native
    t, _directory = _native()
    assemblers = {"aarch64": Ks(KS_ARCH_ARM64, 0), "arm": Ks(KS_ARCH_ARM, KS_MODE_ARM), "thumb": Ks(KS_ARCH_ARM, KS_MODE_THUMB)}
    failures = []

    def add(arch, assembly, prepared=None, registers=None):
        """Append verified bytes while recording assembler limits without substitutions."""
        texts = [assembly] if isinstance(assembly, str) else assembly
        try:
            code, address = [], 0x4000
            for text in texts:
                binary = bytes(assemblers[arch].asm(text, address)[0])
                assert binary
                code.append(binary.hex()); address += len(binary)
            ctx = t.TritonContext(t.ARCH.AARCH64 if arch == "aarch64" else t.ARCH.ARM32)
            ctx.setThumb(arch == "thumb")
            inst = t.Instruction(bytes.fromhex(code[0])); ctx.disassembly(inst)
            row = {"arch": arch, "code": code, "name": "; ".join(texts), "native_id": inst.getType(),
                   "origins": [{"origin": "native-branch-review", "assembly": texts}]}
            if prepared: row["prepared"] = prepared
            if registers: row["registers"] = {k: str(v) for k, v in registers.items()}
            programs.append(row)
        except Exception as error:
            failures.append({"arch": arch, "assembly": texts, "error": str(error)})

    def kind(name, arch):
        return getattr(t.OPCODE.AARCH64 if arch == "aarch64" else t.OPCODE.ARM32, name.upper())

    for load, store in (("ldaxr x4", "stlxr w0, x1"), ("ldaxrb w4", "stlxrb w0, w1"),
                        ("ldaxrh w4", "stlxrh w0, w1"), ("ldxp x4, x5", "stxp w0, x1, x2"),
                        ("ldxr x4", "stxr w0, x1"), ("ldxrb w4", "stxrb w0, w1"),
                        ("ldxrh w4", "stxrh w0, w1")):
        add("aarch64", [f"{load}, [x11]", f"{store}, [x11]", f"{store}, [x11]"])
    for op in ("bfi", "bfxil", "sbfiz", "sbfx", "ubfiz", "ubfx"):
        for width, bits in (("w", 32), ("x", 64)):
            for lsb, size in ((bits - 1, 2), (0, bits), (0, 1), (1, bits - 1)):
                add("aarch64", f"{op} {width}0, {width}1, #1, #1", {
                    "type": kind(op, "aarch64"), "operands": [
                        {"index": 2, "immediate": lsb, "size": bits // 8},
                        {"index": 3, "immediate": size, "size": bits // 8}]})
    add("aarch64", "tst x1, x2", {"flags": 0})
    for op, assembly in (("ld3r", "ld3r {v0.8b, v1.8b, v2.8b}, [x11]"),
                         ("ld4r", "ld4r {v0.8b, v1.8b, v2.8b, v3.8b}, [x11]")):
        add("aarch64", assembly, {"vas": 0})
    add("aarch64", "xtn v0.8b, v1.8h", {"operands": [{"index": 1, "vas": 0}]})
    for arch in ("arm", "thumb"):
        add(arch, "movt r0, #42", {"flags": 1})
        for op in ("smlabb", "sxtb", "sxth", "sxtab", "sxtah", "uxtb", "uxth", "uxtab", "uxtah"):
            operands = "r0, r1, r2, r3" if op == "smlabb" else ("r0, r1, r2" if op in ("sxtab", "sxtah", "uxtab", "uxtah") else "r0, r1")
            add(arch, f"{op} {operands}", {"condition": 1}, {"z": 0})
        for op in ("bfi", "bfc", "sbfx", "ubfx"):
            assembly = f"{op} r0, " + ("" if op == "bfc" else "r1, ") + "#1, #1"
            index = 1 if op == "bfc" else 2
            add(arch, assembly, {"operands": [{"index": index, "immediate": 31, "size": 4}, {"index": index + 1, "immediate": 2, "size": 4}]})
        for op in ("adc", "add", "and", "bic", "eor", "orr", "rsb", "rsc", "sbc", "sub"):
            add(arch, f"{op} r0, r1, #1", {"operands": [{"index": 3, "register": "r2"}]})
        add(arch, "add r0, r1, r2", {"operands": [{"index": 1, "immediate": 1, "size": 4}]})
        add(arch, "umull r0, r1, r2, r3", {"operands": [{"index": 0, "register": "pc"}]})
        add(arch, "add r0, r1, r2", {"condition": 0})
        add(arch, "rev16 r0, r1", {"operands": [{"index": 1, "immediate": 42, "size": 1}]})
        add(arch, "bx r0", {"operands": [{"index": 0, "immediate": 0x4000, "size": 4}]})
        for shift in (0, 10):
            add(arch, "ands r0, r1, r2, lsl #1", {"operands": [{"index": 2, "shift_type": shift}]})
    # Keep the first supplemental recording intact; these follow-up forms append to it.
    for arch in ("arm", "thumb"):
        for op in ("smlabb", "sxtb", "sxth", "sxtab", "sxtab16", "sxtah", "uxtb", "uxth", "uxtab", "uxtah"):
            operands = "r0, r1, r2, r3" if op == "smlabb" else ("r0, r1, r2" if op in ("sxtab", "sxtab16", "sxtah", "uxtab", "uxtah") else "r0, r1")
            add(arch, f"{op} {operands}", {"condition": 2}, {"z": 0})
        add(arch, "lsls r0, r1, #1", {"operands": [{"index": 1, "immediate": 1, "size": 4}]})
        add(arch, "bx r0", {"operands": [{"index": 0, "memory": 0x1000, "size": 4}]})
        add(arch, "ands r0, r1, r2", {"operands": [{"index": 2, "memory": 0x1000, "size": 4}]})
        add(arch, "lsls r0, r1, r2", {"operands": [{"index": 2, "memory": 0x1000, "size": 4}]})
    prior = json.loads((ROOT / "rust/arm-instruction-forms-integration/before-helper-extension/rust/arm-instruction-forms-fixtures/programs.json").read_text(encoding="utf-8"))
    assert programs[:len(prior)] == prior, "Previous program prefix changed"
    for arch in ("arm", "thumb"):
        for op, operands in (("rrx", "r0, r1"), ("sxtb16", "r0, r1"), ("uxtab16", "r0, r1, r2"), ("uxtb16", "r0, r1")):
            add(arch, f"{op} {operands}", {"condition": 2}, {"z": 0})
    (HERE / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    (HERE / "branch-assembly-limits.json").write_text(json.dumps(failures, indent=2) + "\n", encoding="utf-8")
    print(f"Total {len(programs)} programs, {len(failures)} assembly limits")


if __name__ == "__main__":
    main()
