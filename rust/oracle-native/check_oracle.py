import os
from pathlib import Path

import triton
from triton import ARCH, Instruction, TritonContext


HERE = Path(__file__).resolve().parent
MODULE = Path(triton.__file__).resolve()
if MODULE.parent != HERE:
    raise SystemExit(f"wrong Triton module loaded: {MODULE}")

expected_build = os.environ.get("TRITON_EXPECTED_BUILD")
actual_build = str(triton.VERSION.BUILD)
if expected_build and actual_build != expected_build:
    raise SystemExit(f"Triton build mismatch: expected {expected_build}, got {actual_build}")

print(f"loaded {MODULE} (Triton build {actual_build})")

ctx = TritonContext(ARCH.AARCH64)
instruction = Instruction(bytes.fromhex("20f44f38"))
ctx.disassembly(instruction)
operands = instruction.getOperands()
if len(operands) != 3 or operands[-1].getBitSize() != 64:
    raise SystemExit(
        "source-specific LDRB post-index immediate behavior is missing: "
        f"{instruction} -> {[operand.getBitSize() for operand in operands]}"
    )

