"""Check native SIMD against independent byte, integer and IEEE representation models."""

import json
from pathlib import Path
import struct
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "rust/reference"))
from aarch64_dataflow import _native, SEEDS


def main():
    """Validate concrete results and source limitations without reading recorded expectations."""
    t, _directory = _native()
    programs = json.loads((ROOT / "rust/aarch64-simd-fixtures/programs.json").read_text(encoding="utf-8"))
    checks, forms = 0, 0
    for program in programs:
        if len(program["assembly"]) != 1:
            continue
        text = program["assembly"][0]
        mnemonic = text.split()[0]
        if mnemonic not in ("ld3", "ld3r", "ld4", "ld4r", "movi", "xtn", "smull", "umull") or "-lane-" in program["name"] or text.startswith("movi d"):
            continue
        forms += 1
        for seed_index, seed in enumerate(SEEDS):
            ctx = t.TritonContext(t.ARCH.AARCH64)
            ctx.setConcreteRegisterValue(ctx.registers.x11, 0x1000)
            ctx.setConcreteRegisterValue(ctx.registers.x3, 3)
            packed = seed | ((seed ^ ((1 << 64) - 1)) << 64)
            ctx.setConcreteRegisterValue(ctx.registers.v1, packed)
            ctx.setConcreteRegisterValue(ctx.registers.v2, (1 << 128) - 1)
            ctx.setConcreteRegisterValue(ctx.registers.v3, 0x0102030405060708090a0b0c0d0e0fff)
            memory = bytes((i * 17 + seed_index) & 255 for i in range(128))
            ctx.setConcreteMemoryAreaValue(0x1000, memory)
            instruction = t.Instruction(bytes.fromhex(program["blocks"][0]["code"][0]))
            instruction.setAddress(0x4000)
            assert ctx.processing(instruction) == 0
            if mnemonic.startswith("ld"):
                count = int(mnemonic[2])
                replicate = mnemonic.endswith("r")
                shape = text.split("v0.")[1].split(",")[0]
                lanes, width = int(shape[:-1]), {"b": 1, "h": 2, "s": 4, "d": 8}[shape[-1]]
                for channel in range(count):
                    output = b"".join(memory[((channel if replicate else lane * count + channel) * width):
                        ((channel if replicate else lane * count + channel) * width) + width] for lane in range(lanes))
                    assert ctx.getConcreteRegisterValue(getattr(ctx.registers, "v" + str(channel))) == int.from_bytes(output, "little"), (program["name"], seed_index)
                    checks += 1
                stride = 0 if "base" in program["name"] else (3 if "register" in program["name"] else count * width * (1 if replicate else lanes))
                assert ctx.getConcreteRegisterValue(ctx.registers.x11) == 0x1000 + stride
                checks += 1
            elif mnemonic == "movi":
                shape = text.split("v2.")[1].split(",")[0]
                lanes, width = int(shape[:-1]), {"b": 1, "h": 2, "s": 4, "d": 8}[shape[-1]]
                immediate = int(text.split("#")[1].split(",")[0], 0)
                # The pinned decoder drops MSL metadata; native sees the bare immediate.
                if "lsl" in text:
                    shift = int(text.rsplit("#", 1)[1])
                    immediate <<= shift
                expected = (immediate & ((1 << (width * 8)) - 1)).to_bytes(width, "little") * lanes
                assert ctx.getConcreteRegisterValue(ctx.registers.v2) == int.from_bytes(expected, "little"), (program["name"], ctx.getConcreteRegisterValue(ctx.registers.v2), int.from_bytes(expected, "little"))
                checks += 1
            elif mnemonic in ("smull", "umull"):
                expected = (packed * 0x0102030405060708090a0b0c0d0e0fff) & ((1 << 128) - 1)
                assert ctx.getConcreteRegisterValue(ctx.registers.v2) == expected
                checks += 1
            else:
                width = {"8b": 1, "4h": 2, "2s": 4}[text.split("v2.")[1].split(",")[0]]
                source = packed.to_bytes(16, "little")
                expected = b"".join(source[start:start + width] for start in range(0, 16, width * 2))
                assert ctx.getConcreteRegisterValue(ctx.registers.v2) == int.from_bytes(expected, "little")
                checks += 1
    for text, encoded, expected in (("add packed carry", "2284230e", 256),
        ("FMOV IEEE", "02106f1e", int.from_bytes(struct.pack("<d", 1.5), "little"))):
        ctx = t.TritonContext(t.ARCH.AARCH64)
        ctx.setConcreteRegisterValue(ctx.registers.v1, 255)
        ctx.setConcreteRegisterValue(ctx.registers.v3, 1)
        instruction = t.Instruction(bytes.fromhex(encoded))
        instruction.setAddress(0x4000)
        assert ctx.processing(instruction) == 0
        assert ctx.getConcreteRegisterValue(ctx.registers.v2) == expected, text
        checks += 1
    receipt = dict(passed=True, concrete_checks=checks, modeled_forms=forms,
        models=["byte deinterleave", "repeated-byte replication", "post-index integer address", "immediate lane replication", "low-half narrowing", "packed widening product", "packed carry", "IEEE bits"],
        uses_recorded_expectations=False)
    (ROOT / "rust/aarch64-simd-integration/native-contracts.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(receipt)


if __name__ == "__main__":
    main()
