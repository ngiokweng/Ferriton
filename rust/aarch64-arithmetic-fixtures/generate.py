"""Generate scalar arithmetic programs without computing their expected results."""

import json
from pathlib import Path


def main():
    """Write carry, multiply, divide and composed workloads for native recording."""
    here = Path(__file__).resolve().parent
    programs = []

    def add(name, *words, blocks=None):
        blocks = blocks if blocks is not None else [(0x4000, words)]
        programs.append(dict(name=name, blocks=[dict(address=address, code=[
            word.to_bytes(4, "little").hex() for word in code]) for address, code in blocks]))

    for wide in (False, True):
        sf = int(wide) << 31
        width = 64 if wide else 32
        for name, base in (("adc", 0x1a000022), ("adcs", 0x3a000022),
                           ("sbc", 0x5a000022), ("sbcs", 0x7a000022),
                           ("ngc", 0x5a0103e2), ("ngcs", 0x7a0103e2),
                           ("madd", 0x1b000c22), ("msub", 0x1b008c22),
                           ("mul", 0x1b007c22), ("mneg", 0x1b00fc22),
                           ("sdiv", 0x1ac00c22), ("udiv", 0x1ac00822)):
            add(f"{name}-{width}", base | sf)
            add(f"{name}-{width}-minus-one", 0x92800000, base | sf)
            add(f"{name}-{width}-distinct", 0xd2800060, base | sf)
        add(f"sdiv-zero-{width}", (0x1adf0c22 | sf))
        add(f"udiv-zero-{width}", (0x1adf0822 | sf))
        add(f"mul-zero-destination-{width}", 0x1b007c3f | sf)
        add(f"madd-alias-destination-{width}", 0x1b000822 | sf)
        add(f"adcs-carry-chain-{width}", 0x3a000022 | sf, 0x1a000c43 | sf)
        add(f"sbcs-borrow-chain-{width}", 0x7a000022 | sf, 0x5a000c43 | sf)
    for name, base in (("smaddl", 0x9b200c22), ("smsubl", 0x9b208c22),
                       ("smull", 0x9b207c22), ("smnegl", 0x9b20fc22),
                       ("umaddl", 0x9ba00c22), ("umsubl", 0x9ba08c22),
                       ("umull", 0x9ba07c22), ("umnegl", 0x9ba0fc22),
                       ("smulh", 0x9b407c22), ("umulh", 0x9bc07c22)):
        add(name, base)
        add(name + "-distinct", 0x92800000, base)
        add(name + "-alias-destination", (base & ~(31 << 10)) | (2 << 10)
            if name.endswith(("addl", "subl")) else (base & ~31) | 1)
    # Public programs reuse F1 memory, F2 paths and F4a transforms around new operations.
    add("load-multiply-divide-store", 0xf9000161, 0xf9400160, 0x9b010c02,
        0xd2800060, 0x9ac00842, 0xf9000562, 0xd503201f)
    add("long-product-accumulate-store", 0x9b217c02, 0x9ba00c22, 0xf9000162)
    add("wide-product-pair", 0x9bc07c22, 0x9b007c23, 0xf9000162)
    add("carry-flag-diamond", blocks=[
        (0x4000, [0xba000022, 0x540000e2]),
        (0x4008, [0x9b00fc22, 0x14000009]),
        (0x4020, [0x9b000c22, 0x14000003]),
        (0x4030, [0xf9000162])])
    add("divide-signed-overflow", 0xd2f00001, 0x92800000, 0x9ac00c22)
    add("divide-signed-overflow-32", 0x52b00001, 0x12800000, 0x1ac00c22)
    # Keep the first preflight's invalid chains as decoder-error regressions.
    # Carry opcodes reserve bits 15:10; the corrected chains leave those bits zero.
    for wide in (False, True):
        sf = int(wide) << 31
        add(f"carry-chain-valid-{32 if not wide else 64}", 0x3a000022 | sf, 0x1a000043 | sf)
        add(f"borrow-chain-valid-{32 if not wide else 64}", 0x7a000022 | sf, 0x5a000043 | sf)
    (here / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    inputs = []
    for program in range(len(programs)):
        for seed in range(16):
            for entry in range(4):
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
