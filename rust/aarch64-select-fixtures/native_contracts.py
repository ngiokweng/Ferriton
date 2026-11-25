"""Check independent taint combinations and duplicate reads on pinned native Triton."""

import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "rust/reference"))
from aarch64_select import _native


def main():
    """Retain native observations supplementing the sealed full-state corpus."""
    t, _directory = _native()
    observations = []
    for wide in (False, True):
        for bits in range(8):
            for base, expected in ((0x1a800022, bool(bits & 1)), (0x1a800422, bool(bits & 1)),
                                   (0x5a800022, bool(bits & 1)), (0x5a800422, bool(bits & 1)),
                                   (0x1a810422, bool(bits & 2)), (0x1a9f07e2, bool(bits & 2)),
                                   (0x5a9f03e2, bool(bits & 2)), (0x5a810022, bool(bits & 5)),
                                   (0x5a810422, bool(bits & 5))):
                ctx = t.TritonContext(t.ARCH.AARCH64)
                for name, enabled in (("x1", bits & 1), ("z", bits & 2), ("x2", bits & 4)):
                    ctx.setTaintRegister(getattr(ctx.registers, name), bool(enabled))
                word = base | (int(wide) << 31)
                current = t.Instruction(word.to_bytes(4, "little"))
                assert ctx.processing(current) == 0
                actual = ctx.isRegisterTainted(ctx.registers.x2)
                assert actual == expected, (word, bits, actual, expected)
                observations.append(dict(word=word, taint_bits=bits, destination_taint=actual))
    ctx = t.TritonContext(t.ARCH.AARCH64)
    ctx.setConcreteRegisterValue(ctx.registers.z, 1, False)
    reads = []

    def read(owner, register):
        reads.append(register.getName())
        if register.getName() == "x1":
            owner.setConcreteRegisterValue(register, 3 if reads.count("x1") == 1 else 7, False)

    ctx.addCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, read)
    current = t.Instruction(bytes.fromhex("220481da"))
    current.setAddress(0x4000)
    assert ctx.processing(current) == 0
    result = ctx.getConcreteRegisterValue(ctx.registers.x2, False)
    assert reads == ["x1", "x1", "z"] and result == 7, (reads, result)
    receipt = dict(passed=True, independent_taint_observations=observations,
                   duplicate_read=dict(reads=reads, result=result),
                   limit="Supplemental finite checks; sealed corpus supplies full-state differential observations.")
    target = ROOT / "rust/aarch64-select-integration/native-contracts.json"
    target.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(f"Native edge contracts: {len(observations)} taint combinations and duplicate-read mutation passed.")


if __name__ == "__main__":
    main()
