"""Check pinned ARM integer behavior with independent arithmetic and Boolean models."""

import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "rust/reference"))
from aarch64_dataflow import _native


def main():
    """Measure arithmetic edges, multiply/divide and shift boundaries in the native oracle."""
    t, _directory = _native()
    checks = {}
    mask = 0xffffffff

    def signed(value):
        return value if value < 0x80000000 else value - (1 << 32)

    def execute(word, a, b, carry=0, accumulator=0, hi=0):
        ctx = t.TritonContext(t.ARCH.ARM32)
        for name, value in (("r1", a), ("r3", b), ("c", carry), ("r0", accumulator), ("r2", hi)):
            ctx.setConcreteRegisterValue(getattr(ctx.registers, name), value, False)
        inst = t.Instruction(word.to_bytes(4, "little"))
        inst.setAddress(0x4000)
        assert ctx.processing(inst) == 0
        return ctx, inst

    def read(ctx, name):
        return ctx.getConcreteRegisterValue(getattr(ctx.registers, name), False)

    edge = (0, 1, 31, 32, 0x7fffffff, 0x80000000, 0xfffffffe, mask)
    count = 0
    for a in edge:
        for b in edge:
            for carry in (0, 1):
                for name, word in (("adc", 0xe0b12003), ("sbc", 0xe0d12003),
                                   ("rsb", 0xe0712003), ("rsc", 0xe0f12003)):
                    ctx, inst = execute(word, a, b, carry)
                    if name == "adc":
                        wide, signed_wide = a + b + carry, signed(a) + signed(b) + carry
                        expected_c = wide > mask
                    else:
                        lhs, rhs = (b, a) if name in ("rsb", "rsc") else (a, b)
                        borrow = 0 if name == "rsb" else 1 - carry
                        wide, signed_wide = lhs - rhs - borrow, signed(lhs) - signed(rhs) - borrow
                        expected_c = wide >= 0
                    result = wide & mask
                    assert read(ctx, "r2") == result, (name, a, b, carry)
                    assert read(ctx, "c") == int(expected_c), (name, a, b, carry, "carry")
                    assert read(ctx, "n") == result >> 31
                    assert read(ctx, "z") == int(result == 0)
                    assert read(ctx, "v") == int(not -(1 << 31) <= signed_wide < (1 << 31))
                    assert inst.isConditionTaken() and read(ctx, "pc") == 0x4004
                    count += 1
    checks["carry_reverse_arithmetic"] = count
    count = 0
    for a in edge:
        for b in edge:
            for word, expected in ((0xe0120391, a * b), (0xe0320391, a * b + 7), (0xe0620391, 7 - a * b)):
                ctx, _inst = execute(word, a, b, accumulator=7)
                assert read(ctx, "r2") == expected & mask
                count += 1
            for word, signed_op, accumulate in ((0xe0c20391, True, False), (0xe0820391, False, False),
                                               (0xe0e20391, True, True), (0xe0a20391, False, True)):
                ctx, _inst = execute(word, a, b, accumulator=7, hi=3)
                product = signed(a) * signed(b) if signed_op else a * b
                result = (product + ((3 << 32) + 7 if accumulate else 0)) & ((1 << 64) - 1)
                assert read(ctx, "r0") == result & mask
                assert read(ctx, "r2") == result >> 32
                count += 1
            for word, signed_op in ((0xe712f311, True), (0xe732f311, False)):
                ctx, _inst = execute(word, a, b)
                x, y = (signed(a), signed(b)) if signed_op else (a, b)
                quotient = 0 if y == 0 else (abs(x) // abs(y)) * (-1 if (x < 0) != (y < 0) else 1)
                assert read(ctx, "r2") == quotient & mask
                count += 1
    checks["multiply_long_accumulate_divide"] = count
    count = 0
    for a in edge:
        for amount in (0, 1, 7, 31, 32, 33, 255, 256, mask):
            for word, rotate in ((0xe1b02351, False), (0xe1b02371, True)):
                ctx, _inst = execute(word, a, amount, carry=1)
                shift = amount & 255
                if rotate:
                    n = shift % 32
                    expected = ((a >> n) | (a << ((32 - n) % 32))) & mask
                    carry = 1 if shift == 0 else expected >> 31
                else:
                    expected = (signed(a) >> shift) & mask
                    carry = 1 if shift == 0 else ((a >> (shift - 1)) & 1 if shift <= 32 else a >> 31)
                assert read(ctx, "r2") == expected
                assert read(ctx, "c") == carry
                count += 1
    checks["shift_boundaries"] = count
    result = dict(passed=True, native_revision="0ff0315021c416995e169334b25eb84f818caaeb",
                  independent_cases=checks, total=sum(checks.values()),
                  scope="Independent concrete models complement full AST/effect/callback recordings; finite coverage.")
    (ROOT / "rust/arm32-integer-integration/native-contracts.json").write_text(json.dumps(result, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(result))


if __name__ == "__main__":
    main()
