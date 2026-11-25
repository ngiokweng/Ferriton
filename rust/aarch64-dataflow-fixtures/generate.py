"""Generate reproducible integer bytecode and characterization requests for F1."""

import json
from pathlib import Path


def main():
    """Write input-only fixtures, without deriving expected behavior from Rust."""
    here = Path(__file__).resolve().parent
    programs = []

    def add(name, *words):
        programs.append({"name": name, "code": [word.to_bytes(4, "little").hex() for word in words]})

    add("load-compute-store", 0xf9400140, 0x8b010002, 0xf9000162, 0xd503201f)
    add("flags-and-memory", 0xf9400140, 0xab010002, 0xeb010043, 0xf9000163)
    add("constant-builder", 0xd2a24680, 0xf2f579a0, 0x12800002, 0x8b020003)
    for width in (32, 64):
        sf = int(width == 64) << 31
        for sub in (0, 1):
            for flags in (0, 1):
                op = sf | (sub << 30) | (flags << 29)
                add(f"arithmetic-{width}-{sub}-{flags}", op | 0x0b010002)
                add(f"arithmetic-immediate-{width}-{sub}-{flags}", op | 0x11000402)
                add(f"arithmetic-shift-{width}-{sub}-{flags}", op | 0x0b010402)
        add(f"mov-register-{width}", sf | 0x2a0103e0)
        add(f"neg-{width}", sf | 0x4b0103e0)
        add(f"negs-{width}", sf | 0x6b0103e0)
        add(f"cmp-{width}", sf | 0x6b01001f)
        add(f"cmn-{width}", sf | 0x2b01001f)
        for hw in range(width // 16):
            for base, name in ((0x52800000, "movz"), (0x12800000, "movn"), (0x72800000, "movk")):
                add(f"{name}-{width}-{hw}", sf | base | (hw << 21) | (0x1234 << 5))
    add("add-extended", 0x8b21c002)
    add("add-sp", 0x910023ff, 0x910003e0)
    for size, high in ((4, 0xb9000000), (8, 0xf9000000)):
        add(f"load-{size}", high | 0x00400140)
        add(f"store-{size}", high | 0x00000140)
        add(f"load-offset-{size}", high | 0x00400540)
        add(f"store-offset-{size}", high | 0x00000540)
    add("load-preindex", 0xf8408d40)
    add("load-postindex", 0xf8408540)
    add("store-preindex", 0xf8008d40)
    add("store-postindex", 0xf8008540)
    add("load-index", 0xf8637940)
    add("store-index", 0xf8237940)
    add("load-literal", 0x58000040)
    add("store-alias-base", 0xf800854a)
    add("late-decode-error", 0xd503201f, 0xffffffff)
    add("nop", 0xd503201f)
    add("empty")
    (here / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    inputs = []
    for program in range(len(programs)):
        for seed in range(8):
            for entry in (0, 1, 2, 3):
                inputs.append(dict(program=program, seed=seed, modes=seed, entry=entry, hook=0))
        for entry in range(6):
            for hook in range(1, 7):
                inputs.append(dict(program=program, seed=7, modes=2, entry=entry, hook=hook))
    with (here / "inputs.jsonl").open("w", encoding="utf-8") as stream:
        for value in inputs:
            stream.write(json.dumps({"fn": "scenario", "args": [json.dumps(value, separators=(",", ":"))]}) + "\n")
    print(f"Generated {len(programs)} bytecode programs and {len(inputs)} requests.")


if __name__ == "__main__":
    main()
