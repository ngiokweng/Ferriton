"""Assemble system families and complete position-independent control programs."""

import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT / "target/f4f-tools"))
from keystone import Ks, KS_ARCH_ARM64


def main():
    """Write input-only native cases for every system/auth handler and public route."""
    assembler = Ks(KS_ARCH_ARM64, 0)
    programs = []

    def add(name, *instructions, address=0x4000):
        code = [bytes(assembler.asm(text, address + index * 4)[0]).hex()
                if isinstance(text, str) else text.to_bytes(4, "little").hex()
                for index, text in enumerate(instructions)]
        programs.append(dict(name=name, assembly=instructions, blocks=[dict(address=address, code=code)]))

    for op in ("adr", "adrp"):
        for target in (0, 0x1000, 0x4000, 0x5000, 0x8000):
            add(f"{op}-{target:x}", f"{op} x2, #{target}")
        add(f"{op}-zero-register", f"{op} xzr, #0x5000")
    for op in ("dmb", "dsb"):
        for barrier in ("sy", "ish", "ishst", "ishld", "nsh", "osh", "st", "ld"):
            add(f"{op}-{barrier}", f"{op} {barrier}")
    add("isb-sy", "isb sy")
    for immediate in (0, 1, 0xffff):
        add(f"brk-{immediate}", f"brk #{immediate}")
        add(f"svc-{immediate}", f"svc #{immediate}")
    for register in ("tpidr_el0", "tpidrro_el0", "tpidr_el1", "nzcv", "fpcr", "fpsr",
                     "sctlr_el1", "cntfrq_el0", "cntpct_el0", "cntvct_el0", "midr_el1",
                     "mpidr_el1", "id_aa64pfr0_el1"):
        add("mrs-" + register, f"mrs x2, {register}")
        if register in ("tpidr_el0", "tpidrro_el0", "tpidr_el1", "nzcv", "fpcr", "fpsr", "sctlr_el1"):
            add("msr-" + register, f"msr {register}, x1", f"mrs x2, {register}")
            add("msr-zero-" + register, f"msr {register}, xzr", f"mrs x2, {register}")
    # Keystone predates Armv8.3 pointer authentication; use architectural words.
    for name, word in (("pacia", 0xdac10022), ("pacib", 0xdac10422),
                       ("paciza", 0xdac123e2), ("pacizb", 0xdac127e2),
                       ("pacia-sp", 0xdac103e2), ("pacib-sp", 0xdac107e2)):
        add(name, word)
    branches = (("braa", 0xd71f0822), ("brab", 0xd71f0c22),
                ("braaz", 0xd61f083f), ("brabz", 0xd61f0c3f),
                ("blraa", 0xd73f0822), ("blrab", 0xd73f0c22),
                ("blraaz", 0xd63f083f), ("blrabz", 0xd63f0c3f))
    for name, word in branches:
        add(name, word)
        add(name + "-lr-source", (word & ~(31 << 5)) | (30 << 5))
    add("system-roundtrip-barriers", "msr tpidr_el0, x1", "dmb ish", "mrs x2, tpidr_el0", "dsb ish", "isb sy", "svc #7")
    add("addressed-copy", "adrp x11, #0x1000", "ldr x2, [x11]", "add x2, x2, x1", "str x2, [x11]", "dmb ish")
    add("breakpoint-stops-block", "add x2, x1, #1", "brk #7", "add x2, x2, #2")
    for name, word in branches:
        add(name + "-program", "adr x1, #0x4040", word)
        programs[-1]["blocks"] += [dict(address=0x4040, code=["22040091", "c0035fd6"])]
        if name.startswith("blr"):
            programs[-1]["blocks"] += [dict(address=0x4008, code=["210000d4"])]
    (HERE / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    count = 0
    with (HERE / "inputs.jsonl").open("w", encoding="utf-8") as stream:
        for index in range(len(programs)):
            requests = [(s, s % 8, e, 0) for s in range(8) for e in (0, 1)]
            requests += [(7, m, e, 0) for e in (2, 3, 4, 5) for m in (0, 2, 6)]
            requests += [(7, 2, e, h) for h in range(1, 11) for e in (0, 1)]
            for seed, modes, entry, hook in requests:
                arg = dict(program=index, seed=seed, modes=modes, entry=entry, hook=hook)
                stream.write(json.dumps(dict(fn="scenario", args=[json.dumps(arg, separators=(",", ":"))])) + "\n")
                count += 1
    print(dict(programs=len(programs), requests=count))


if __name__ == "__main__":
    main()
