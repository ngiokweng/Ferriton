"""Generate conditional-comparison inputs without computing expected observations."""

import json
from pathlib import Path


def main():
    """Write W/X register/immediate conditions, fallback flags and complete workloads."""
    here = Path(__file__).resolve().parent
    programs = []

    def add(name, *words):
        programs.append(dict(name=name, blocks=[dict(address=0x4000, code=[
            word.to_bytes(4, "little").hex() for word in words])]))

    for wide in (False, True):
        sf, width = int(wide) << 31, 64 if wide else 32
        for name, base in (("ccmn", 0x3a400020), ("ccmp", 0x7a400020)):
            for immediate in (False, True):
                operand = (3 << 16) | (int(immediate) << 11)
                for condition in range(16):
                    add(f"{name}-{width}-{'imm' if immediate else 'reg'}-cond-{condition}",
                        base | sf | operand | (condition << 12) | (condition ^ 5))
            for nzcv in range(16):
                add(f"{name}-{width}-fallback-{nzcv}", base | sf | (3 << 16) | nzcv)
            add(f"{name}-{width}-zero-first", (base & ~(31 << 5)) | sf | (31 << 5) | (3 << 16))
            add(f"{name}-{width}-zero-second", base | sf | (31 << 16))
            for immediate in (0, 1, 31):
                add(f"{name}-{width}-imm-edge-{immediate}", base | sf | (1 << 11) | (immediate << 16) | 0xa00f)

    add("compare-chain-select-store", 0xeb00003f, 0xfa430820, 0x9a9f17e2, 0xf9000162)
    add("range-mask-store", 0xf1000c3f, 0xfa5f8820, 0xda9f97e2, 0xf9000162)
    add("conditional-add-select-store", 0xeb1f003f, 0xba43582a, 0x9a80b022, 0xf9000162)
    add("load-compare-chain-store", 0xf9000161, 0xf9400160, 0xeb03001f,
        0xfa430800, 0x9a9f17e2, 0xf9000162, 0xd503201f)
    add("fallback-then-consumer", 0xfa43e82f, 0xba435820, 0x9a80c022, 0xf9000162)
    programs.append(dict(name="conditional-compare-diamond", blocks=[
        dict(address=0x4000, code=[w.to_bytes(4, "little").hex() for w in
             (0xeb00003f, 0xfa430820, 0x54000080)]),
        dict(address=0x400c, code=[w.to_bytes(4, "little").hex() for w in
             (0xd2800022, 0x14000003)]),
        dict(address=0x4018, code=[(0xd2800042).to_bytes(4, "little").hex()]),
        dict(address=0x401c, code=[(0xf9000162).to_bytes(4, "little").hex()])]))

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
