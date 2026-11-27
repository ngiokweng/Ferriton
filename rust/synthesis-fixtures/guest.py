"""Record real ARM instruction producers and consumers of synthesized shared expressions."""

import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "rust/reference"))
from synthesis import _native


def main():
    """Write native guest observations for AArch64, ARM and Thumb with variable reevaluation."""
    t, _ = _native()
    rows = []
    for name, thumb, codes in (
        ("aarch64", False, (0x2A2003E1, 0x11000421, 0x11000443)),
        ("arm32", False, (0xE1E01000, 0xE2811001, 0xE2823001)),
        ("thumb", True, (0x43C1, 0x1C49, 0x1C53)),
    ):
        ctx = t.TritonContext(t.ARCH.AARCH64 if name == "aarch64" else t.ARCH.ARM32)
        ctx.setThumb(thumb)
        registers = [getattr(ctx.registers, ("w" if name == "aarch64" else "r") + str(i)) for i in range(4)]
        ctx.setConcreteRegisterValue(registers[0], 37)
        variable = ctx.symbolizeRegister(registers[0], "guest_input")
        for index, code in enumerate(codes[:2]):
            inst = t.Instruction(0x4000 + index * (2 if thumb else 4), code.to_bytes(2 if thumb else 4, "little"))
            assert ctx.processing(inst) == t.EXCEPTION.NO_FAULT
        source = ctx.getRegisterAst(registers[1])
        before = str(source)
        output = ctx.synthesize(source, constant=False, subexpr=True, opaque=False)
        assert output is not None
        ast = ctx.getAstContext()
        assigned = ast.zx(32, output) if name == "aarch64" else output
        expr = ctx.newSymbolicExpression(assigned, "synthesized guest value")
        ctx.assignSymbolicExpressionToRegister(expr, ctx.registers.x2 if name == "aarch64" else registers[2])
        last = t.Instruction(0x5000, codes[2].to_bytes(2 if thumb else 4, "little"))
        assert ctx.processing(last) == t.EXCEPTION.NO_FAULT
        observed = []
        for value in (0, 1, 37, 0xFFFFFFFF):
            ctx.setConcreteVariableValue(variable, value)
            observed.append([str(source.evaluate()), str(output.evaluate()), str(ctx.getRegisterAst(registers[3]).evaluate())])
        rows.append(dict(architecture=name, input=before, output=str(output), hash=str(output.getHash()),
                         width=output.getBitvectorSize(), level=output.getLevel(), values=observed,
                         source_unchanged=before == str(source), current_solver=ctx.getSolver()))
    path = Path(__file__).parent / "native-guest.json"
    path.write_text(json.dumps(rows, indent=2) + "\n", encoding="utf-8")
    print(f"Recorded {len(rows)} real native producer/synthesis/assignment/consumer programs")


if __name__ == "__main__":
    main()
