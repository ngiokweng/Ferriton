"""Assemble immutable ARM/Thumb packet, pair and exclusive memory programs."""

import json
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "target/f4f-tools"))
from keystone import Ks, KS_ARCH_ARM, KS_MODE_ARM, KS_MODE_THUMB


def main():
    """Generate decoded forms and six-route workloads before recording the oracle."""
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
        for name in ("ldrb", "ldrh", "ldrsb", "ldrsh", "strb", "strh"):
            for suffix, address in (("plain", "[r11]"), ("offset", "[r11, #2]"),
                                    ("negative", "[r11, #-2]"), ("pre", "[r11, #2]!"),
                                    ("post", "[r11], #2"), ("post-negative", "[r11], #-2"),
                                    ("register", "[r11, r3]")):
                add(f"{arch}-{name}-{suffix}", f"{name} r2, {address}", thumb)
            if not thumb:
                add(f"{arch}-{name}-conditional", f"{name}eq r2, [r11, #1]!", thumb)
                if name.startswith("ldr"):
                    add(f"{arch}-{name}-post-reg", f"{name} r2, [r11], r3", thumb)
            else:
                # Keystone needs the IT statement and its consumer assembled together.
                data, _ = Ks(KS_ARCH_ARM, KS_MODE_THUMB).asm(f"it eq; {name}eq r2, [r11]", 0x4000)
                programs.append(dict(name=f"{arch}-it-{name}", thumb=True, assembly=f"it eq; {name}eq r2, [r11]",
                    blocks=[dict(address=0x4000, code=[bytes(data[:2]).hex(), bytes(data[2:]).hex()])]))
        for name in ("ldrd", "strd"):
            for suffix, address in (("plain", "[r11]"), ("offset", "[r11, #8]"),
                                    ("negative", "[r11, #-8]"), ("pre", "[r11, #8]!"),
                                    ("post", "[r11], #8"), ("post-negative", "[r11], #-8")):
                add(f"{arch}-{name}-{suffix}", f"{name} r2, r3, {address}", thumb)
            if not thumb:
                add(f"{arch}-{name}-conditional", f"{name}eq r2, r3, [r11]", thumb)
        add(f"{arch}-exclusive-success", "ldrex r2, [r11]; add r2, r2, #1; strex r0, r2, [r11]; strex r0, r1, [r11]", thumb)
        add(f"{arch}-exclusive-failure", "strex r0, r1, [r11]", thumb)
        add(f"{arch}-exclusive-different-address", "ldrex r2, [r11]; add r11, r11, #4; strex r0, r1, [r11]", thumb)
        add(f"{arch}-packet", "ldrsb r2, [r11]; ldrh r3, [r11, #2]; add r2, r2, r3; strh r2, [r11, #8]; strb r2, [r11, #10]", thumb)
        add(f"{arch}-pair-copy", "ldrd r2, r3, [r11], #8; strd r2, r3, [r11]", thumb)
    add("arm-false-exclusive-load", "ldrexeq r2, [r11]; strex r0, r1, [r11]")
    add("arm-false-exclusive-store", "ldrex r2, [r11]; strexeq r0, r1, [r11]; strex r0, r1, [r11]")
    programs.append(dict(name="arm-narrow-base-overlap", thumb=False,
        assembly="ldrb r11, [r11], #1", blocks=[dict(address=0x4000, code=["01b0dbe4"])]))
    add("arm-pair-register-post", "strd r2, r3, [r11], r1")
    (here / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    inputs = []
    for program in range(len(programs)):
        for seed in range(16):
            inputs.append(dict(program=program, seed=seed, modes=seed % 8, entry=seed % 6, hook=0))
        for entry in range(6):
            for mode in (0, 2, 6):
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
