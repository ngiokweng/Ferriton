"""Generate conditional-selection bytecode without computing expected observations."""

import json
from pathlib import Path


def main():
    """Write scalar conditions, aliases, overlap cases and complete select workloads."""
    here = Path(__file__).resolve().parent
    programs = []

    def add(name, *words):
        programs.append(dict(name=name, blocks=[dict(address=0x4000, code=[
            word.to_bytes(4, "little").hex() for word in words])]))

    for wide in (False, True):
        sf, width = int(wide) << 31, 64 if wide else 32
        for name, base in (("csel", 0x1a800022), ("csinc", 0x1a800422),
                           ("csinv", 0x5a800022), ("csneg", 0x5a800422)):
            for condition in range(16):
                add(f"{name}-{width}-cond-{condition}", base | sf | (condition << 12))
            add(f"{name}-{width}-overlap", (base & ~31) | sf | 1)
            add(f"{name}-{width}-zero-destination", (base & ~31) | sf | 31)
            add(f"{name}-{width}-zero-input", (base & ~(31 << 16)) | sf | (31 << 16))
        # The alias condition is the inverse of the encoded condition. AL/NV
        # remain base instructions when Capstone does not select an alias.
        for name, base in (("cinc", 0x1a810422), ("cinv", 0x5a810022),
                           ("cneg", 0x5a810422), ("cset", 0x1a9f07e2),
                           ("csetm", 0x5a9f03e2)):
            for condition in (0, 1, 4, 8, 10, 12):
                add(f"{name}-{width}-cond-{condition}", base | sf | (condition << 12))
            add(f"{name}-{width}-overlap", (base & ~31) | sf | 1)
    add("signed-max-store", 0xeb00003f, 0x9a80c022, 0xf9000162)
    add("unsigned-min-store", 0xeb00003f, 0x9a803022, 0xf9000162)
    add("load-compare-select-store", 0xf9000161, 0xf9400160, 0xeb03001f,
        0x9a83b002, 0xf9000562, 0xd503201f)
    add("condition-mask-mix-store", 0xeb00003f, 0xda9f03e2, 0xca010042, 0xf9000162)
    add("conditional-absolute-store", 0xeb1f003f, 0xda815422, 0xf9000162)
    add("select-chain-store", 0x9a800022, 0x9a818443, 0xda80b062, 0xf9000162)
    (here / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    inputs = []
    for program in range(len(programs)):
        for seed in range(16):
            for entry in (0, 1):
                inputs.append(dict(program=program, seed=seed, modes=seed % 8, entry=entry, hook=0))
        for mode in range(8):
            for entry in (2, 3):
                inputs.append(dict(program=program, seed=0, modes=mode, entry=entry, hook=0))
        for entry in range(6):
            for hook in range(1, 9):
                inputs.append(dict(program=program, seed=7, modes=2, entry=entry, hook=hook))
    with (here / "inputs.jsonl").open("w", encoding="utf-8") as stream:
        for request in inputs:
            stream.write(json.dumps(dict(fn="scenario", args=[json.dumps(request, separators=(",", ":"))])) + "\n")
    print(f"Generated {len(programs)} programs and {len(inputs)} native inputs.")


if __name__ == "__main__":
    main()
