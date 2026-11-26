"""Compare sealed native outputs with independent signed-integer and byte-memory models."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SEEDS = (0, 1, 0x7fffffff, 0x80000000, 0xffffffff, 0x7fffffffffffffff, 0x8000000000000000, 0xffffffffffffffff)
SHIFTS = (0, 1, 31, 32, 33, 255, 0xffffffff, 3)


def signed_half(value, top):
    """Return the signed selected 16-bit word of a 32-bit input."""
    value = (value >> (16 if top else 0)) & 0xffff
    return value - 0x10000 if value & 0x8000 else value


def main():
    """Check packed math, caller copies/restores, false PUSH and table target execution."""
    programs = json.loads((ROOT / "rust/arm32-completion-fixtures/programs.json").read_text(encoding="utf-8"))
    checks = 0
    for line in (ROOT / "rust/arm32-completion-unit/cases.jsonl").read_text(encoding="utf-8").split("\n"):
        if not line:
            continue
        case = json.loads(line)
        result = json.loads(case["ok"])
        if not isinstance(result, dict):
            continue
        arg = json.loads(case["args"][0])
        if arg["hook"] or result["error"]:
            continue
        name = programs[arg["program"]]["name"]
        seed = SEEDS[arg["seed"] % 8] & 0xffffffff
        registers = result["registers"]
        value = lambda reg: int(registers[reg][0])
        memory = bytes((i * 37 + arg["seed"] * 17 + 128) & 255 for i in range(96))
        actual = bytes.fromhex(result["memory"])
        for mnemonic in ("smlabb", "smlabt", "smlatb", "smlatt"):
            if name in {f"{arch}-{mnemonic}{suffix}" for arch in ("arm", "thumb") for suffix in ("", "-overlap", "-conditional")}:
                top1, top2 = mnemonic[-2] == "t", mnemonic[-1] == "t"
                overlap = name.endswith("-overlap")
                accumulator = seed if overlap else seed ^ 0x12345678
                expected = (signed_half(seed, top1) * signed_half(seed, top2) + accumulator) & 0xffffffff
                if name.endswith("-conditional") and not ((arg["seed"] >> 1) & 1):
                    expected = seed ^ 0x80000000
                assert value("r1" if overlap else "r2") == expected, (name, arg)
                checks += 1
        if name.endswith("umaal-plain") or name.endswith("umaal-overlap"):
            overlap = name.endswith("overlap")
            lo, hi = (seed, seed) if overlap else (seed ^ 0x80000000, SHIFTS[arg["seed"] % 8])
            expected = (seed * seed + hi + lo) & 0xffffffffffffffff
            assert value("r0" if overlap else "r2") == expected & 0xffffffff, (name, arg)
            assert value("r1" if overlap else "r3") == expected >> 32, (name, arg)
            checks += 2
        if "-pkhbt-" in name and name.rsplit("-", 1)[1].isdigit():
            shift = int(name.rsplit("-", 1)[1])
            assert value("r2") == (((seed << shift) & 0xffff0000) | (seed & 0xffff)), (name, arg)
            checks += 1
        if "-pkhtb-" in name and name.rsplit("-", 1)[1] in ("1", "16", "31"):
            shift = int(name.rsplit("-", 1)[1])
            signed = seed - 0x100000000 if seed & 0x80000000 else seed
            assert value("r2") == ((seed & 0xffff0000) | ((signed >> shift) & 0xffff)), (name, arg)
            checks += 1
        if name.endswith("multi-copy"):
            assert actual[32:48] == memory[16:32]
            assert value("r11") == 0x1020
            checks += 2
        if name.endswith("stack-dsp") or name.endswith("stack-return"):
            assert value("sp") == 0x1020 and value("r0") == seed and value("r1") == seed
            assert value("r4") == seed ^ 0x12345678
            checks += 4
        if name == "arm-push-conditional" and not ((arg["seed"] >> 1) & 1):
            assert actual[48:52] == (0x1020).to_bytes(4, "little")
            assert value("sp") == 0x1020
            checks += 2
        if name in ("thumb-tbb-dispatch", "thumb-tbh-dispatch"):
            expected = ((seed ^ 0x80000000) + 1) & 0xffffffff
            assert value("r2") == expected
            assert actual[20:24] == expected.to_bytes(4, "little")
            checks += 2
        if name == "thumb-adr-unaligned-pc":
            assert value("r2") == 0x400e
            checks += 1
    assert checks > 1000, checks
    receipt = dict(passed=True, independent_checks=checks,
        scope="Native recorded signed halfword products, UMAAL independent addends, packed shifts, byte copies, stack restores, false PUSH, unaligned ADR and complete table branches; no Rust outputs.")
    (ROOT / "rust/arm32-completion-integration/native-contracts.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(receipt)


if __name__ == "__main__":
    main()
