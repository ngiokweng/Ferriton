"""Assemble input-only field workloads; expected observations come from native Triton."""

import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "target/f4f-tools"))
from keystone import Ks, KS_ARCH_ARM, KS_ARCH_ARM64, KS_MODE_ARM, KS_MODE_THUMB, KS_MODE_V8


def main():
    """Cover decoded forms, boundaries, conditions, aliases and composed caller programs."""
    here = Path(__file__).resolve().parent
    collections = [[], []]
    arm, thumb = Ks(KS_ARCH_ARM, KS_MODE_ARM | KS_MODE_V8), Ks(KS_ARCH_ARM, KS_MODE_THUMB | KS_MODE_V8)
    a64 = Ks(KS_ARCH_ARM64, 0)

    def add(arch, name, instructions, compact=False):
        assembler = (thumb if compact else arm) if arch == 0 else a64
        if compact and len(instructions) == 2 and instructions[0] == "it eq":
            encoded = bytes(assembler.asm("; ".join(instructions))[0])
            code = [encoded[:2].hex(), encoded[2:].hex()]
        else:
            try:
                code = [bytes(assembler.asm(text)[0]).hex() for text in instructions]
            except Exception as error:
                raise RuntimeError((name, instructions)) from error
        collections[arch].append(dict(name=name, thumb=compact,
            assembly=instructions, blocks=[dict(address=0x4000, code=code)]))

    for wide in (False, True):
        reg, bits = ("x", 64) if wide else ("w", 32)
        for op in ("bfi", "bfxil", "sbfiz", "sbfx", "ubfiz", "ubfx"):
            for lsb, width in ((1, 1), (5, 8), (bits - 1, 1), (1, bits - 1)):
                add(1, f"{op}-{bits}-{lsb}-{width}", [f"{op} {reg}2, {reg}1, #{lsb}, #{width}"])
            add(1, f"{op}-{bits}-overlap", [f"{op} {reg}1, {reg}1, #7, #9"])
            if op != "bfi":
                add(1, f"{op}-{bits}-zero-lsb", [f"{op} {reg}2, {reg}1, #0, #8"])
        for op in ("sxtb", "sxth", "uxtb", "uxth"):
            # UXTB/UXTH X encodings alias to existing W-width forms.
            if wide and op.startswith("u"):
                continue
            add(1, f"{op}-{bits}", [f"{op} {reg}2, w1"])
        if wide:
            add(1, "sxtw", ["sxtw x2, w1"])
        add(1, f"parse-pack-store-{bits}", [f"ubfx {reg}0, {reg}1, #5, #11",
            f"sbfx {reg}2, {reg}1, #16, #8", f"bfi {reg}0, {reg}2, #12, #8",
            f"bfxil {reg}2, {reg}0, #4, #12", "str x2, [x11]"])
    for compact in (False, True):
        for op in ("bfc", "bfi", "sbfx", "ubfx"):
            for lsb, width in ((0, 1), (5, 8), (31, 1), (0, 32)):
                args = "r2" if op == "bfc" else "r2, r1"
                add(0, f"{op}-{compact}-{lsb}-{width}", [f"{op} {args}, #{lsb}, #{width}"], compact)
            if not compact:
                args = "r2" if op == "bfc" else "r2, r1"
                add(0, f"{op}-conditional", [f"{op}eq {args}, #5, #8"])
        for op in ("sxtb", "sxth", "sxtb16", "uxtb", "uxth", "uxtb16",
                   "sxtab", "sxtah", "sxtab16", "uxtab", "uxtah", "uxtab16"):
            if compact and ("16" in op or "a" in op):
                continue
            args = "r2, r0, r1" if "a" in op else "r2, r1"
            for rotation in (0, 8, 16, 24):
                suffix = f", ror #{rotation}" if rotation else ""
                add(0, f"{op}-{compact}-ror-{rotation}", [f"{op} {args}{suffix}"], compact)
        for op in ("rbit", "rev", "rev16", "revsh"):
            add(0, f"{op}-{compact}", [f"{op} r2, r1"], compact)
            if compact:
                add(0, f"it-{op}", ["it eq", f"{op}eq r2, r1"], compact)
        add(0, f"parse-pack-store-{compact}", ["ubfx r0, r1, #5, #11",
            "sbfx r2, r1, #16, #8", "bfi r0, r2, #12, #8", "rev r2, r0",
            "str r2, [r11]"], compact)
    for arch, name in enumerate(("arm32", "aarch64")):
        (here / (name + "-programs.json")).write_text(json.dumps(collections[arch], indent=2) + "\n", encoding="utf-8")
    with (here / "inputs.jsonl").open("w", encoding="utf-8") as stream:
        for arch, programs in enumerate(collections):
            for program in range(len(programs)):
                requests = [(s, s % 8, e, 0) for s in range(16) for e in (0, 1)]
                requests += [(7, m, e, 0) for e in (2, 3, 4, 5) for m in (0, 2, 6)]
                requests += [(7, 2, e, h) for h in range(1, 9) for e in (0, 1, 4, 5)]
                for seed, modes, entry, hook in requests:
                    arg = dict(arch=arch, program=program, seed=seed, modes=modes, entry=entry, hook=hook)
                    stream.write(json.dumps(dict(fn="scenario", args=[json.dumps(arg, separators=(",", ":"))])) + "\n")
    print({"arm32": len(collections[0]), "aarch64": len(collections[1])})


if __name__ == "__main__":
    main()
