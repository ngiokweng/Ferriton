"""Assemble the remaining ARM32 handlers and complete stack/DSP caller programs."""

import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "target/f4f-tools"))
from keystone import Ks, KS_ARCH_ARM, KS_MODE_ARM, KS_MODE_THUMB


def main():
    """Freeze decoded input forms and the six-route request matrix before recording."""
    here = Path(__file__).resolve().parent
    programs = []

    def add(name, assembly, thumb=False):
        assembler = Ks(KS_ARCH_ARM, KS_MODE_THUMB if thumb else KS_MODE_ARM)
        code, address = [], 0x4000
        for statement in assembly.split(";"):
            data, _ = assembler.asm(statement.strip(), address)
            assert data, (name, statement)
            code.append(bytes(data).hex())
            address += len(data)
        programs.append(dict(name=name, thumb=thumb, assembly=assembly,
                             blocks=[dict(address=0x4000, code=code)]))

    for thumb in (False, True):
        arch = "thumb" if thumb else "arm"
        for name in ("smlabb", "smlabt", "smlatb", "smlatt"):
            add(f"{arch}-{name}", f"{name} r2, r0, r1, r4", thumb)
            add(f"{arch}-{name}-overlap", f"{name} r1, r0, r1, r1", thumb)
            if not thumb:
                add(f"{arch}-{name}-conditional", f"{name}eq r2, r0, r1, r4", thumb)
        for name in ("pkhbt", "pkhtb"):
            for shift in (0, 1, 16, 31):
                suffix = f", {'lsl' if name == 'pkhbt' else 'asr'} #{shift}" if shift else ""
                if thumb:
                    # Keystone omits Thumb PKH despite the native decoder accepting it.
                    operand = ((shift >> 2) << 12) | (2 << 8) | ((shift & 3) << 6) | (int(name == 'pkhtb') << 5) | 1
                    programs.append(dict(name=f"{arch}-{name}-{shift}", thumb=True,
                        assembly=f"{name} r2, r0, r1{suffix}", blocks=[dict(address=0x4000,
                        code=["c0ea" + operand.to_bytes(2, "little").hex()])]))
                else:
                    add(f"{arch}-{name}-{shift}", f"{name} r2, r0, r1{suffix}", thumb)
            if not thumb:
                add(f"{arch}-{name}-conditional", f"{name}eq r2, r0, r1, {'lsl' if name == 'pkhbt' else 'asr'} #16", thumb)
        for operands, suffix in (("r2, r3, r0, r1", "plain"), ("r0, r1, r0, r1", "overlap")):
            add(f"{arch}-umaal-{suffix}", f"umaal {operands}", thumb)
        for register_list in ("r0, r1", "r0, r1, r2, r3, r4, r14"):
            suffix = "short" if "r14" not in register_list else "long"
            add(f"{arch}-push-{suffix}", f"push {{{register_list}}}", thumb)
            add(f"{arch}-pop-{suffix}", f"pop {{{register_list}}}", thumb)
        for name in ("ldm", "stm", "stmib"):
            if thumb and name == "stmib":
                continue
            for writeback in (False, True):
                add(f"{arch}-{name}-{'wb' if writeback else 'plain'}",
                    f"{name} r11{'!' if writeback else ''}, {{r0, r1, r2, r3}}", thumb)
            if not thumb:
                add(f"{arch}-{name}-conditional", f"{name}eq r11!, {{r0, r1, r2, r3}}")
        add(f"{arch}-adr", "adr r2, #0x20", thumb)
        if not thumb:
            add("arm-adr-negative", "adr r2, #-0x20")
            add("arm-push-conditional", "pusheq {r0, r1, r14}")
            add("arm-pop-conditional", "popeq {r0, r1, r14}")
            add("arm-pop-pc", "pop {r0, r1, pc}")
            add("arm-ldm-pc", "ldm r11!, {r0, r1, pc}")
            add("arm-stm-pc", "stm r11!, {r0, r1, pc}")
            add("arm-stmib-pc", "stmib r11!, {r0, r1, pc}")
        else:
            add("thumb-pop-pc", "pop {r0, r1, pc}", True)
            add("thumb-ldm-pc", "ldm r11!, {r0, r1, pc}", True)
            for name in ("tbb", "tbh"):
                index = "r3" if name == "tbb" else "r3, lsl #1"
                add(f"thumb-{name}", f"{name} [r11, {index}]", True)
                add(f"thumb-{name}-pc", f"{name} [pc, {index}]", True)
        add(f"{arch}-stack-dsp", "push {r0, r1, r4, r14}; smlabb r2, r0, r1, r4; str r2, [r11]; pop {r0, r1, r4, r14}", thumb)
        add(f"{arch}-multi-copy", "ldm r11!, {r0, r1, r2, r3}; stm r11!, {r0, r1, r2, r3}", thumb)
        add(f"{arch}-wide-dot", "push {r0, r1}; umaal r2, r3, r0, r1; strd r2, r3, [r11]; pop {r0, r1}", thumb)
    (here / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    inputs = []
    for program in range(len(programs)):
        for seed in range(16):
            mode = seed % 8
            if "smla" in programs[program]["name"] and "overlap" in programs[program]["name"] and mode == 6:
                continue
            inputs.append(dict(program=program, seed=seed, modes=mode, entry=seed % 6, hook=0))
        for entry in range(6):
            for mode in (0, 2, 6):
                if "smla" in programs[program]["name"] and "overlap" in programs[program]["name"] and mode == 6:
                    continue
                inputs.append(dict(program=program, seed=7, modes=mode, entry=entry, hook=0))
        for hook in range(1, 13):
            for entry in (0, 4):
                inputs.append(dict(program=program, seed=7, modes=2, entry=entry, hook=hook))
    with (here / "inputs.jsonl").open("w", encoding="utf-8") as stream:
        for request in inputs:
            stream.write(json.dumps(dict(fn="scenario", args=[json.dumps(request, separators=(",", ":"))])) + "\n")
    print(f"Generated {len(programs)} programs and {len(inputs)} requests.")


if __name__ == "__main__":
    main()
