"""Check conditional comparisons against independent arithmetic and condition models."""

import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "rust/reference"))
from aarch64_comparison import _native


def condition(code, flags):
    """Evaluate one encoded condition on an architectural NZCV nibble."""
    n, z, c, v = [bool(flags & bit) for bit in (8, 4, 2, 1)]
    return (z, not z, c, not c, n, not n, v, not v,
            c and not z, not c or z, n == v, n != v,
            not z and n == v, z or n != v, True, True)[code]


def arithmetic(a, b, width, sub):
    """Return exact fixed-width NZCV using integer arithmetic rather than native ASTs."""
    mask, sign = (1 << width) - 1, 1 << (width - 1)
    a, b = a & mask, b & mask
    result = ((a - b) if sub else (a + b)) & mask
    carry = a >= b if sub else a + b > mask
    overflow = bool(((a ^ b) if sub else ~(a ^ b)) & (a ^ result) & sign)
    return (int(bool(result & sign)) << 3) | (int(result == 0) << 2) | (int(carry) << 1) | int(overflow)


def flags(ctx):
    """Read an architectural NZCV nibble without invoking callbacks."""
    return sum(ctx.getConcreteRegisterValue(getattr(ctx.registers, name), False) << bit
               for name, bit in (("n", 3), ("z", 2), ("c", 1), ("v", 0)))


def main():
    """Prove finite truth/fallback, arithmetic, taint, snapshot and callback contracts."""
    t, _directory = _native()
    matrix, edge_cases, taint_cases = 0, 0, 0
    for wide in (False, True):
        width = 64 if wide else 32
        for sub in (False, True):
            for immediate in (False, True):
                base = (0x7a400020 if sub else 0x3a400020) | (int(wide) << 31)
                operand = (1 << 16) | (1 << 11) if immediate else 0
                for code in range(16):
                    for incoming in range(16):
                        for fallback in range(16):
                            ctx = t.TritonContext(t.ARCH.AARCH64)
                            ctx.setConcreteRegisterValue(ctx.registers.x0, 1, False)
                            for name, bit in (("n", 3), ("z", 2), ("c", 1), ("v", 0)):
                                ctx.setConcreteRegisterValue(getattr(ctx.registers, name), (incoming >> bit) & 1, False)
                            inst = t.Instruction((base | operand | (code << 12) | fallback).to_bytes(4, "little"))
                            inst.setAddress(0x4000)
                            assert ctx.processing(inst) == 0
                            expected = arithmetic(0, 1, width, sub) if condition(code, incoming) else fallback
                            assert flags(ctx) == expected, (width, sub, immediate, code, incoming, fallback, flags(ctx), expected)
                            assert not inst.isConditionTaken() and not ctx.getPathConstraints()
                            matrix += 1
            for a, b in ((0, 0), (0, 1), (1, 1), ((1 << width) - 1, 1),
                         (1 << (width - 1), 1), ((1 << (width - 1)) - 1, 1),
                         (1 << (width - 1), (1 << width) - 1)):
                ctx = t.TritonContext(t.ARCH.AARCH64)
                ctx.setConcreteRegisterValue(ctx.registers.x1, a, False)
                ctx.setConcreteRegisterValue(ctx.registers.x0, b, False)
                inst = t.Instruction(((0x7a40e020 if sub else 0x3a40e020) | (int(wide) << 31)).to_bytes(4, "little"))
                inst.setAddress(0x4000)
                assert ctx.processing(inst) == 0
                assert flags(ctx) == arithmetic(a, b, width, sub)
                edge_cases += 1
            for bits in range(8):
                ctx = t.TritonContext(t.ARCH.AARCH64)
                for name, enabled in (("x1", bits & 1), ("x0", bits & 2), ("z", bits & 4)):
                    ctx.setTaintRegister(getattr(ctx.registers, name), bool(enabled))
                # EQ is false: fallback still receives data-source taint, ignoring flag taint.
                inst = t.Instruction(((0x7a40002f if sub else 0x3a40002f) | (int(wide) << 31)).to_bytes(4, "little"))
                inst.setAddress(0x4000)
                assert ctx.processing(inst) == 0 and flags(ctx) == 15
                assert all(ctx.isRegisterTainted(getattr(ctx.registers, name)) == bool(bits & 3) for name in ("c", "n", "v", "z"))
                assert [e.getComment() for e in inst.getSymbolicExpressions()] == [
                    "CCMP temporary operation" if sub else "CCMN temporary operation",
                    "Carry flag", "Negative flag", "Overflow flag", "Zero flag", "Program Counter"]
                taint_cases += 1
    ctx = t.TritonContext(t.ARCH.AARCH64)
    ctx.setConcreteRegisterValue(ctx.registers.x0, 1, False)
    ctx.setConcreteRegisterValue(ctx.registers.c, 1, False)
    reads, writes = [], []

    def read(owner, register):
        reads.append(register.getName())

    def write(owner, register, value):
        writes.append(register.getName())

    ctx.addCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, read)
    ctx.addCallback(t.CALLBACK.SET_CONCRETE_REGISTER_VALUE, write)
    inst = t.Instruction((0xfa408020).to_bytes(4, "little"))
    inst.setAddress(0x4000)
    assert ctx.processing(inst) == 0 and flags(ctx) == 8
    assert reads == ["x1", "x0", "c", "z"] and writes == ["c", "n", "v", "z", "pc"]
    metadata = [[op.getType(), op.getBitSize()] for op in inst.getOperands()]
    receipt = dict(passed=True, condition_fallback_combinations=matrix,
                   independent_arithmetic_cases=edge_cases, taint_combinations=taint_cases,
                   snapshot=dict(flags=flags(ctx), reads=reads, writes=writes, operands=metadata),
                   limit="Finite native assertions; full-state recorded corpus is a separate oracle.")
    (ROOT / "rust/aarch64-comparison-integration/native-contracts.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt))


if __name__ == "__main__":
    main()
