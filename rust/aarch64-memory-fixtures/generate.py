"""Assemble input-only memory families and real caller sequences for native recording."""

import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(ROOT / "target/f4f-tools"))
from keystone import Ks, KS_ARCH_ARM64


def main():
    """Cover related scalar/vector transfers, signed widths, pairs and atomic loops."""
    assembler = Ks(KS_ARCH_ARM64, 0)
    programs = []

    def add(name, *instructions):
        code = [bytes(assembler.asm(text)[0]).hex() for text in instructions]
        programs.append(dict(name=name, assembly=instructions, blocks=[dict(address=0x4000, code=code)]))

    for op in ("ldr", "ldrb", "ldrh", "ldrsb", "ldrsh", "ldrsw"):
        registers = ("x2",) if op == "ldrsw" else (("w2",) if op in ("ldrb", "ldrh") else ("w2", "x2"))
        for reg in registers:
            for suffix, address in (("base", "[x11]"), ("offset", "[x11, #8]"),
                                    ("pre", "[x11, #8]!"), ("post", "[x11], #8"),
                                    ("negative", "[x11], #-8"), ("index", "[x11, x3]")):
                add(f"{op}-{reg}-{suffix}", f"{op} {reg}, {address}")
    for op in ("str", "strb", "strh"):
        for reg in (("w1", "x1") if op == "str" else ("w1",)):
            for suffix, address in (("base", "[x11]"), ("pre", "[x11, #8]!"),
                                    ("post", "[x11], #8"), ("index", "[x11, x3]")):
                add(f"{op}-{reg}-{suffix}", f"{op} {reg}, {address}")
    for prefix in ("ldur", "ldtr", "ldar", "ldapr", "ldapur", "ldxr", "ldaxr"):
        for suffix in ("", "b", "h"):
            op = prefix + suffix
            registers = ("w2", "x2") if not suffix else ("w2",)
            for reg in registers:
                # RCpc/unscaled acquire instructions use their architectural encodings;
                # Keystone's bundled assembler predates these mnemonic spellings.
                if prefix in ("ldapr", "ldapur"):
                    size = (3 if reg.startswith("x") else 2) if not suffix else (0 if suffix == "b" else 1)
                    word = (size << 30) | (0x38bfc000 if prefix == "ldapr" else 0x19400000) | (11 << 5) | 2
                    programs.append(dict(name=f"{op}-{reg}", assembly=[f"{op} {reg}, [x11]"], blocks=[dict(address=0x4000, code=[word.to_bytes(4, "little").hex()])]))
                else:
                    add(f"{op}-{reg}", f"{op} {reg}, [x11]")
        if prefix in ("ldur", "ldtr", "ldapur"):
            for suffix in ("sb", "sh", "sw"):
                for reg in (("x2",) if suffix == "sw" else ("w2", "x2")):
                    op = prefix + suffix
                    if prefix == "ldapur":
                        size = {"sb": 0, "sh": 1, "sw": 2}[suffix]
                        opc = 2 if reg.startswith("x") else 3
                        word = (size << 30) | 0x19000000 | (opc << 22) | (11 << 5) | 2
                        programs.append(dict(name=f"{op}-{reg}", assembly=[f"{op} {reg}, [x11]"], blocks=[dict(address=0x4000, code=[word.to_bytes(4, "little").hex()])]))
                    else:
                        add(f"{op}-{reg}", f"{op} {reg}, [x11]")
    for prefix in ("stur", "sttr", "stlr", "stlur"):
        for suffix in ("", "b", "h"):
            op = prefix + suffix
            for reg in (("w1", "x1") if not suffix else ("w1",)):
                if prefix == "stlur":
                    size = (3 if reg.startswith("x") else 2) if not suffix else (0 if suffix == "b" else 1)
                    word = (size << 30) | 0x19000000 | (11 << 5) | 1
                    programs.append(dict(name=f"{op}-{reg}", assembly=[f"{op} {reg}, [x11]"], blocks=[dict(address=0x4000, code=[word.to_bytes(4, "little").hex()])]))
                else:
                    add(f"{op}-{reg}", f"{op} {reg}, [x11]")
    for op in ("ldp", "ldnp", "stp", "stnp", "ldpsw", "ldxp"):
        for prefix in (("x",) if op == "ldpsw" else ("w", "x")):
            operands = f"{prefix}0, {prefix}2"
            add(f"{op}-{prefix}", f"{op} {operands}, [x11]")
            if op in ("ldp", "stp", "ldpsw"):
                for name, address in (("pre", "[x11, #8]!"), ("post", "[x11], #8")):
                    add(f"{op}-{prefix}-{name}", f"{op} {operands}, {address}")
    for load, store in (("ldxr", "stxr"), ("ldaxr", "stlxr"), ("ldxrb", "stxrb"),
                        ("ldaxrb", "stlxrb"), ("ldxrh", "stxrh"), ("ldaxrh", "stlxrh")):
        for prefix in (("w", "x") if not load.endswith(("b", "h")) else ("w",)):
            add(f"{store}-{prefix}-fail", f"{store} w0, {prefix}1, [x11]")
            add(f"{store}-{prefix}-success-retry", f"{load} {prefix}2, [x11]",
                f"{store} w0, {prefix}1, [x11]", f"{store} w0, {prefix}1, [x11]")
    for prefix in ("w", "x"):
        add(f"stxp-{prefix}-fail", f"stxp w3, {prefix}0, {prefix}1, [x11]")
        add(f"stxp-{prefix}-success", f"ldxp {prefix}0, {prefix}2, [x11]", f"stxp w3, {prefix}0, {prefix}1, [x11]")
    for reg in ("b2", "h2", "s2", "d2", "q2"):
        for op in ("ldr", "str", "ldur", "stur"):
            add(f"vector-{op}-{reg}", f"{op} {reg}, [x11]")
    for reg in ("s", "d", "q"):
        for op in ("ldp", "stp", "ldnp", "stnp"):
            add(f"vector-{op}-{reg}", f"{op} {reg}0, {reg}2, [x11]")
    add("signed-packet-copy", "ldrsb x0, [x11]", "ldrsh x2, [x11, #2]", "add x2, x0, x2", "strh w2, [x11, #24]")
    add("pair-copy-and-advance", "ldp x0, x2, [x11], #16", "add x2, x2, x1", "stp x0, x2, [x11], #16")
    add("atomic-increment", "ldaxr x2, [x11]", "add x2, x2, #1", "stlxr w0, x2, [x11]")
    add("load-literal", "ldr x2, #0x1000")
    add("signed-load-literal", "ldrsw x2, #0x1000")
    (HERE / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    with (HERE / "inputs.jsonl").open("w", encoding="utf-8") as stream:
        for index in range(len(programs)):
            requests = [(s, s % 8, e, 0) for s in range(8) for e in (0, 1)]
            requests += [(7, m, e, 0) for e in (2, 3, 4, 5) for m in (0, 2, 6)]
            requests += [(7, 2, e, h) for h in range(1, 12) for e in (0, 1)]
            for seed, modes, entry, hook in requests:
                arg = dict(program=index, seed=seed, modes=modes, entry=entry, hook=hook)
                stream.write(json.dumps(dict(fn="scenario", args=[json.dumps(arg, separators=(",", ":"))])) + "\n")
    print(dict(programs=len(programs), requests=len(programs) * len(requests)))


if __name__ == "__main__":
    main()
