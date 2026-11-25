"""Generate input bytecode for coherent ARM/Thumb integer workloads."""

import json
from pathlib import Path


def main():
    """Cover scalar families, conditional forms, shifts and caller programs."""
    here = Path(__file__).resolve().parent
    programs = []

    def add(name, *words, thumb=False):
        programs.append(dict(name=name, thumb=thumb, blocks=[dict(address=0x4000, code=[
            word if isinstance(word, str) else word.to_bytes(2 if thumb else 4, "little").hex()
            for word in words])]))

    # ARM data-processing encoding shares operand/condition fields across these handlers.
    for name, op in (("and", 0), ("eor", 1), ("rsb", 3), ("adc", 5), ("sbc", 6),
                     ("rsc", 7), ("orr", 12), ("bic", 14)):
        for flags in (False, True):
            base = 0xe0012003 | (op << 21) | (int(flags) << 20)
            for suffix, bits in (("reg", 0), ("lsl", 2 << 7), ("asr", (3 << 7) | 0x40),
                                 ("reg-ror", 0x70 | (1 << 8))):
                add(f"arm-{name}-{'s' if flags else 'plain'}-{suffix}", base | bits)
            add(f"arm-{name}-{'s' if flags else 'plain'}-imm", (base & ~0xfff) | (1 << 25) | 0x402)
        for condition in (0, 1, 8, 11):
            add(f"arm-{name}-condition-{condition}", (condition << 28) | (op << 21) | 0x00112003)
        add(f"arm-{name}-overlap", 0xe0011003 | (op << 21))
    for name, op in (("tst", 8), ("teq", 9)):
        for suffix, bits in (("reg", 0), ("lsr", 0x20 | (7 << 7)), ("rrx", 0x60),
                             ("imm", (1 << 25) | 0x400)):
            add(f"arm-{name}-{suffix}", 0xe0110003 | (op << 21) | bits)
        add(f"arm-{name}-conditional", 0x00110003 | (op << 21))
    for suffix, bits in (("reg", 0), ("lsl", 0x180), ("rrx", 0x60), ("imm", (1 << 25) | 0x400)):
        add("arm-mvn-" + suffix, 0xe1f02001 | bits)
    for name, shift in (("asr", 2), ("ror", 3)):
        for flags in (False, True):
            for amount in (1, 7, 31):
                add(f"arm-{name}-{flags}-imm-{amount}", 0xe1a02001 | (int(flags) << 20) | (shift << 5) | (amount << 7))
            add(f"arm-{name}-{flags}-register", 0xe1a02311 | (int(flags) << 20) | (shift << 5))
    add("arm-rrx", 0xe1a02061)
    add("arm-rrxs", 0xe1b02061)
    add("arm-clz", 0xe16f2f11)
    add("arm-clz-false", 0x016f2f11)
    for name, word in (("mul", 0xe0020391), ("muls", 0xe0120391),
                       ("mla", 0xe0220391), ("mlas", 0xe0320391), ("mls", 0xe0620391),
                       ("umull", 0xe0820391), ("umulls", 0xe0920391),
                       ("umlal", 0xe0a20391), ("umlals", 0xe0b20391),
                       ("smull", 0xe0c20391), ("smulls", 0xe0d20391),
                       ("smlal", 0xe0e20391), ("smlals", 0xe0f20391),
                       ("sdiv", 0xe712f311), ("udiv", 0xe732f311)):
        add("arm-" + name, word)
        add("arm-" + name + "-conditional", word & 0x0fffffff)
    # Thumb compact operations are decoded to the same native scalar handlers.
    for name, halfword in (("and", 0x400a), ("eor", 0x404a), ("asr-reg", 0x410a),
                           ("adc", 0x414a), ("sbc", 0x418a), ("ror", 0x41ca),
                           ("tst", 0x420a), ("orr", 0x430a), ("mul", 0x434a),
                           ("bic", 0x438a), ("mvn", 0x43ca), ("asr-imm", 0x11ca)):
        add("thumb-" + name, halfword, thumb=True)
        add("thumb-it-" + name, 0xbf08, halfword, thumb=True)
    # Native-only ORN encoding has no ARM compact counterpart.
    for name, code in (("orn", "61ea0302"), ("orns", "71ea0302"),
                       ("clz", "b1fa81f2"), ("sdiv", "91fbf3f2"),
                       ("udiv", "b1fbf3f2"), ("mla", "01fb0322"),
                       ("mls", "01fb1322"), ("smull", "81fb0320"),
                       ("umull", "a1fb0320"), ("smlal", "c1fb0320"),
                       ("umlal", "e1fb0320")):
        add("thumb-wide-" + name, code, thumb=True)
    add("arm-mix-carry-multiply-store", 0xe0012003, 0xe0222181, 0xe0b22003,
        0xe0220391, 0xe732f311, 0xe58b2000)
    add("arm-long-accumulate-store", 0xe0c20391, 0xe0b20391, 0xe58b0000, 0xe58b2004)
    add("arm-test-conditional-mix", 0xe1310003, 0x10212003, 0x01e02001, 0xe58b2000)
    add("thumb-mix-store", 0x460a, 0x404a, 0x41da, 0x415a, 0x435a, 0x601a, thumb=True)
    (here / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    inputs = []
    for program in range(len(programs)):
        for seed in range(16):
            for entry in (0, 1):
                inputs.append(dict(program=program, seed=seed, modes=seed % 8, entry=entry, hook=0))
        for entry in (2, 3, 4, 5):
            for mode in (0, 2, 6):
                inputs.append(dict(program=program, seed=7, modes=mode, entry=entry, hook=0))
        for hook in range(1, 9):
            for entry in (0, 1, 4, 5):
                inputs.append(dict(program=program, seed=7, modes=2, entry=entry, hook=hook))
    with (here / "inputs.jsonl").open("w", encoding="utf-8") as stream:
        for request in inputs:
            stream.write(json.dumps(dict(fn="scenario", args=[json.dumps(request, separators=(",", ":"))])) + "\n")
    print(f"Generated {len(programs)} programs and {len(inputs)} native inputs.")


if __name__ == "__main__":
    main()
