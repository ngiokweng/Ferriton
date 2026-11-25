"""Generate input-only AArch64 branch and bounded program fixtures for F2."""

import json
from pathlib import Path


def main():
    """Write bytecodes and requests without consulting the Rust implementation."""
    here = Path(__file__).resolve().parent
    programs = []

    def add(name, *words, blocks=None):
        blocks = blocks if blocks is not None else [(0x4000, words)]
        programs.append({"name": name, "blocks": [
            {"address": address, "code": [w.to_bytes(4, "little").hex() for w in code]}
            for address, code in blocks]})

    for condition in range(16):
        add(f"b-condition-{condition}", 0x54000100 | condition)
    add("b", 0x14000008)
    add("bl", 0x94000008)
    add("blr", 0xd63f0020)
    add("blr-link-alias", 0xd63f03c0)
    add("br", 0xd61f0020)
    add("ret", 0xd65f03c0)
    add("ret-register", 0xd65f0020)
    for wide in (0, 1):
        for nonzero in (0, 1):
            add(f"cb-{wide}-{nonzero}", 0x34000101 | (wide << 31) | (nonzero << 24))
            for bit in ([0, 15, 31] if not wide else [32, 47, 63]):
                add(f"tb-{bit}-{nonzero}", 0x36000101 | ((bit >> 5) << 31)
                    | ((bit & 31) << 19) | (nonzero << 24))
    for wide in (0, 1):
        add(f"tst-register-{wide}", 0x6a01001f | (wide << 31))
        add(f"tst-shift-{wide}", 0x6a410c1f | (wide << 31))
        add(f"tst-immediate-{wide}", (0xf240001f if wide else 0x7200001f))
    add("compare-diamond", blocks=[
        (0x4000, [0xf100003f, 0x540000e0]),
        (0x4008, [0x91000422, 0x14000009]),
        (0x4020, [0xd28000e2, 0x14000003]),
        (0x4030, [0xf9000162, 0xd503201f])])
    add("test-diamond", blocks=[
        (0x4000, [0xf240003f, 0x540000e1]),
        (0x4008, [0xd2800022, 0x14000009]),
        (0x4020, [0xd2800042, 0x14000003]),
        (0x4030, [0xf9000162])])
    add("call-return", blocks=[
        (0x4000, [0x94000008]),
        (0x4004, [0xf9000162, 0x1400000e]),
        (0x4020, [0x91001422, 0xd65f03c0])])
    add("countdown-loop", blocks=[
        (0x4000, [0xd2800063]),
        (0x4004, [0xf1000463, 0x54ffffe1]),
        (0x400c, [0xf9000163])])
    add("branch-before-tail", 0x14000008, 0xd2800022)
    add("call-before-tail", 0x94000008, 0xd2800022)
    add("conditional-before-tail", 0xb4000101, 0xd2800022)
    add("decode-before-branch", 0x14000008, 0xffffffff)
    add("equal-destinations", 0xb4000021)
    add("backward-b", 0x17ffffff)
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
        for value in inputs:
            stream.write(json.dumps({"fn": "scenario", "args": [json.dumps(value, separators=(",", ":"))]}) + "\n")
    print(f"Generated {len(programs)} programs and {len(inputs)} requests.")


if __name__ == "__main__":
    main()
