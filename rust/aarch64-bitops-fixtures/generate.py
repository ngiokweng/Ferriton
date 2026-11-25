"""Generate input-only AArch64 logical, shift and permutation program workloads."""

import json
from pathlib import Path


def main():
    """Write scalar W/X programs and native callback/mode requests before porting."""
    here = Path(__file__).resolve().parent
    programs = []

    def add(name, *words, blocks=None):
        blocks = blocks if blocks is not None else [(0x4000, words)]
        programs.append(dict(name=name, blocks=[dict(address=address, code=[
            word.to_bytes(4, "little").hex() for word in code]) for address, code in blocks]))

    for wide in (False, True):
        sf = int(wide) << 31
        width = 64 if wide else 32
        for name, base in (("and", 0x0a000022), ("ands", 0x6a000022),
                           ("bic", 0x0a200022), ("bics", 0x6a200022),
                           ("orr", 0x2a000022), ("orn", 0x2a200022),
                           ("eor", 0x4a000022), ("eon", 0x4a200022)):
            add(f"{name}-{width}", base | sf)
            for shift, count in ((0, 1), (1, width - 1), (2, 3), (3, 7)):
                add(f"{name}-{width}-shift-{shift}", base | sf | (shift << 22) | (count << 10))
        for name, base in (("and", 0x12000022), ("orr", 0x32000022),
                           ("eor", 0x52000022), ("ands", 0x72000022)):
            add(f"{name}-immediate-{width}", base | sf | ((1 << 22) if wide else 0) | (7 << 10))
        add(f"mvn-{width}", 0x2a2103e2 | sf)
        add(f"mvn-ror-{width}", 0x2ae11fe2 | sf)
        for name, base in (("lsl", 0x1ac02022), ("lsr", 0x1ac02422),
                           ("asr", 0x1ac02822), ("ror", 0x1ac02c22)):
            add(f"{name}-variable-{width}", base | sf)
            for count in (width - 1, width, width + 1, 255):
                add(f"{name}-variable-{width}-count-{count}", 0xd2800000 | (count << 5), base | sf)
        for count in sorted({1, 7, 31, width - 1}):
            add(f"lsl-immediate-{width}-{count}", 0x53000022 | sf | ((1 << 22) if wide else 0)
                | (((width - count) % width) << 16) | ((width - 1 - count) << 10))
            add(f"lsr-immediate-{width}-{count}", 0x53000022 | sf | ((1 << 22) if wide else 0)
                | (count << 16) | ((width - 1) << 10))
            add(f"asr-immediate-{width}-{count}", 0x13000022 | sf | ((1 << 22) if wide else 0)
                | (count << 16) | ((width - 1) << 10))
            add(f"ror-immediate-{width}-{count}", 0x13810022 | sf | ((1 << 22) if wide else 0) | (count << 10))
        for count in (0, 1, width - 1):
            add(f"extr-{width}-{count}", 0x13800022 | sf | ((1 << 22) if wide else 0) | (count << 10))
        for name, base in (("rbit", 0x5ac00022), ("rev16", 0x5ac00422),
                           ("rev", 0x5ac00c22 if wide else 0x5ac00822),
                           ("clz", 0x5ac01022), ("cls", 0x5ac01422)):
            add(f"{name}-{width}", base | sf)
        if wide:
            add("rev32-64", 0xdac00822)
        add(f"and-zero-source-{width}", 0x0a1f0022 | sf)
        add(f"eor-zero-destination-{width}", 0x4a00003f | sf)
    add("load-mix-rotate-store", 0xf9400160, 0xca010002, 0x93c21c42, 0x92401c42,
        0xf9000562, 0xd503201f)
    add("bit-scan-and-permute", 0xdac00022, 0xdac01042, 0x9ac22022, 0xdac00c42, 0xf9000162)
    add("logical-flag-diamond", blocks=[
        (0x4000, [0xea000022, 0x540000e0]),
        (0x4008, [0xdac00042, 0x14000009]),
        (0x4020, [0xaa2103e2, 0x14000003]),
        (0x4030, [0xf9000162])])
    add("rotate-countdown", blocks=[
        (0x4000, [0xaa0103e2, 0xd2800063]),
        (0x4008, [0x93c20442, 0xf1000463, 0x54ffffc1]),
        (0x4014, [0xf9000162])])
    (here / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    inputs = []
    for program in range(len(programs)):
        for seed in range(16):
            for entry in (0, 1, 2, 3):
                inputs.append(dict(program=program, seed=seed, modes=seed % 8, entry=entry, hook=0))
        for mode in range(8):
            inputs.append(dict(program=program, seed=0, modes=mode, entry=1, hook=0))
        for entry in range(6):
            for hook in range(1, 9):
                inputs.append(dict(program=program, seed=7, modes=2, entry=entry, hook=hook))
    with (here / "inputs.jsonl").open("w", encoding="utf-8") as stream:
        for request in inputs:
            stream.write(json.dumps(dict(fn="scenario", args=[json.dumps(request, separators=(",", ":"))])) + "\n")
    print(f"Generated {len(programs)} programs and {len(inputs)} native inputs.")


if __name__ == "__main__":
    main()
