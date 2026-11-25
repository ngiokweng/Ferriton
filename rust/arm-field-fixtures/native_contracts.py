"""Check native field values against independent masks, sign arithmetic and lane models."""

import json
from pathlib import Path
import re
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "rust/reference"))
from aarch64_dataflow import _native


def extended(value, bits, signed):
    """Interpret the low bits as signed or unsigned with unbounded Python arithmetic."""
    value &= (1 << bits) - 1
    return value - (1 << bits) if signed and value & (1 << (bits - 1)) else value


def model(assembly, source, old, base, width):
    """Compute one assembled scalar result independently of the original AST implementation."""
    op = assembly.split()[0]
    numbers = [int(n) for n in re.findall(r"#(\d+)", assembly)]
    mask = (1 << width) - 1
    source &= mask
    if op in ("bfi", "bfxil", "bfc", "sbfx", "ubfx", "sbfiz", "ubfiz"):
        lsb, bits = numbers
        field = (1 << bits) - 1
        if op == "bfc":
            return old & ~(field << lsb) & mask
        if op == "bfi":
            return ((old & ~(field << lsb)) | ((source & field) << lsb)) & mask
        if op == "bfxil":
            return ((old & ~field) | ((source >> lsb) & field)) & mask
        if op.endswith("fiz"):
            return (extended(source, bits, op[0] == "s") << lsb) & mask
        return extended(source >> lsb, bits, op[0] == "s") & mask
    if op.startswith(("sxt", "uxt")):
        if numbers:
            shift = numbers[0]
            source = ((source >> shift) | (source << (32 - shift))) & 0xffffffff
        signed = op[0] == "s"
        if op.endswith("16"):
            low = extended(source, 8, signed)
            high = extended(source >> 16, 8, signed)
            if "a" in op:
                low += base & 0xffff
                high += base >> 16
            return (low & 0xffff) | ((high & 0xffff) << 16)
        bits = 32 if op.endswith("w") else 16 if op.endswith("h") else 8
        result = extended(source, bits, signed)
        return (result + (base if "a" in op else 0)) & mask
    if op == "rbit":
        return int(f"{source:032b}"[::-1], 2)
    if op == "rev":
        return int.from_bytes(source.to_bytes(4, "little"), "big")
    if op == "rev16":
        return ((source & 0x00ff00ff) << 8) | ((source & 0xff00ff00) >> 8)
    if op == "revsh":
        low = ((source & 255) << 8) | ((source >> 8) & 255)
        return extended(low, 16, True) & mask
    raise AssertionError(assembly)


def main():
    """Compare every single-operation form over bit/sign/lane boundaries and retained bits."""
    t, _directory = _native()
    total = [0, 0]
    seeds = [0, 1, 0x7f, 0x80, 0x7fff, 0x8000, 0x7fffffff, 0x80000000,
             0xffffffff, 0x7fffffffffffffff, 0x8000000000000000, 0xffffffffffffffff,
             0x0123456789abcdef, 0x80ff7f018001ff00]
    for arch, name in enumerate(("arm32", "aarch64")):
        programs = json.loads((ROOT / "rust/arm-field-fixtures" / (name + "-programs.json")).read_text(encoding="utf-8"))
        for program in programs:
            if len(program["assembly"]) != 1 or "conditional" in program["name"]:
                continue
            assembly = program["assembly"][0]
            width = 64 if arch and assembly.split()[1].startswith("x") else 32
            for seed in seeds:
                owner = t.TritonContext(t.ARCH.AARCH64 if arch else t.ARCH.ARM32)
                if not arch:
                    owner.setThumb(program["thumb"])
                reg = "x" if arch else "r"
                mask = (1 << (64 if arch else 32)) - 1
                old, base = 0xa55a123456789abc & mask, 0x7fff8000fffffff1 & mask
                for index, value in ((0, base), (1, seed & mask), (2, old)):
                    owner.setConcreteRegisterValue(getattr(owner.registers, reg + str(index)), value, False)
                instruction = t.Instruction(bytes.fromhex(program["blocks"][0]["code"][0]))
                instruction.setAddress(0x4000)
                assert owner.processing(instruction) == 0
                dst = int(assembly.split()[1][1:].rstrip(","))
                expected = model(assembly, seed, (seed if dst == 1 else old), base, width)
                actual = owner.getConcreteRegisterValue(getattr(owner.registers, reg + str(dst)), False)
                assert actual == expected, (program["name"], seed, actual, expected)
                # Boundary encodings can decode as existing shifts with immediate effects.
                field_ids = {465, 466, 467, 468, 469, 470, 479, 480, 481, 483, 484} if arch else {9, 10, 123, 231}
                if instruction.getType() in field_ids:
                    assert not instruction.getReadImmediates(), program["name"]
                total[arch] += 1
    receipt = dict(passed=True, independent_native_cases=sum(total), arm32=total[0], aarch64=total[1],
        limit="Independent concrete arithmetic; symbolic/callback state is checked by the frozen full-state corpus.")
    (ROOT / "rust/arm-field-integration/native-contracts.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt))


if __name__ == "__main__":
    main()
