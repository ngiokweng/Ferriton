"""Generate input-only ARM/Thumb programs and execution requests for F3."""

import json
from pathlib import Path


def main():
    """Write coherent workloads and individual handler/condition boundaries."""
    here = Path(__file__).resolve().parent
    programs = []

    def add(name, *words, thumb=False, blocks=None):
        blocks = blocks if blocks is not None else [(0x4000, words)]
        programs.append(dict(name=name, thumb=thumb, blocks=[dict(address=a, code=[
            w if isinstance(w, str) else w.to_bytes(2 if thumb else 4, "little").hex()
            for w in code]) for a, code in blocks]))

    for condition in range(15):
        for name, word in [("mov", 0x01a02001), ("adds", 0x00912001), ("subs", 0x00512001),
                           ("cmp", 0x03510001), ("b", 0x0a000006)]:
            add(f"arm-{name}-cc-{condition}", (condition << 28) | word)
    for name, word in [("movw", 0xe3012234), ("movt", 0xe3452678), ("mov-pc-source", 0xe1a0200f),
                       ("mov-pc-destination", 0xe1a0f001), ("movs", 0xe1b02001),
                       ("movs-lsl", 0xe1b02081), ("movs-lsr", 0xe1b020a1),
                       ("add-pc", 0xe28f2004), ("cmn", 0xe3710001),
                       ("ldr", 0xe59b2000), ("str", 0xe58b1000),
                       ("ldr-pre", 0xe5bb2004), ("str-pre", 0xe5ab1004),
                       ("ldr-post", 0xe49b2004), ("str-post", 0xe48b1004),
                       ("ldr-false", 0x059b2000), ("str-false", 0x058b1000),
                       ("bx", 0xe12fff11), ("blx-register", 0xe12fff31),
                       ("bl", 0xeb000006), ("blx-immediate", 0xfa000006)]:
        add("arm-" + name, word)
    for name, code in [("mov", [0x460a]), ("movs", [0x2207]), ("adds", [0x1c4a]),
                       ("subs", [0x1e4a]), ("cmp", [0x2901]), ("ldr", [0x681a]),
                       ("str", [0x6019]), ("bx", [0x4708]), ("blx-register", [0x4788]),
                       ("cbz", [0xb171]), ("cbnz", [0xb971]),
                       ("it-eq", [0xbf08, 0x2207]), ("ite-eq", [0xbf0c, 0x2207, 0x2209]),
                       ("ittt-ne", [0xbf1e, 0x2207, 0x3201, 0x3a01])]:
        add("thumb-" + name, *code, thumb=True)
    add("arm-load-compute-store", 0xe59b1000, 0xe2812005, 0xe58b2004, 0xe320f000)
    add("arm-diamond", blocks=[(0x4000, [0xe3510000, 0x0a000006]),
        (0x4008, [0xe2812005, 0xea000007]), (0x4024, [0xe3a02007]), (0x4030, [0xe58b2000])])
    add("arm-thumb-call-return", blocks=[(0x4000, [0xe3041101, 0xe12fff31]),
        (0x4008, [0xe58b2000, 0xea00000b]), (0x4100, ["0722", "7047"])])
    add("thumb-arm-call-return", thumb=True, blocks=[(0x4000, ["45f20001", 0x4788]),
        (0x4006, [0x601a, 0xe015]), (0x5000, ["0720a0e3", "1eff2fe1"])])
    add("arm-countdown", blocks=[(0x4000, [0xe3a03003]),
        (0x4004, [0xe2533001, 0x1afffffd]), (0x400c, [0xe58b3000])])
    add("thumb-countdown", thumb=True, blocks=[(0x4000, [0x2303]),
        (0x4002, [0x3b01, 0xd1fd]), (0x4006, [0x601b])])
    add("arm-branch-before-tail", 0xea000006, 0xe3a02007)
    add("thumb-branch-before-tail", 0xe00e, 0x2207, thumb=True)
    (here / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    inputs = []
    for program in range(len(programs)):
        for seed in range(16):
            for entry in (0, 1, 2, 3):
                inputs.append(dict(program=program, seed=seed, modes=seed % 8, entry=entry, hook=0))
        for entry in range(6):
            for hook in range(1, 9):
                inputs.append(dict(program=program, seed=7, modes=2, entry=entry, hook=hook))
        for seed in (0, 1):
            inputs.append(dict(program=program, seed=seed, modes=0, entry=1, hook=0))
    with (here / "inputs.jsonl").open("w", encoding="utf-8") as stream:
        for value in inputs:
            stream.write(json.dumps(dict(fn="scenario", args=[json.dumps(value, separators=(",", ":"))])) + "\n")
    print(f"Generated {len(programs)} programs and {len(inputs)} requests.")


if __name__ == "__main__":
    main()
