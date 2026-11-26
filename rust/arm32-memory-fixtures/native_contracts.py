"""Check recorded native observations with independent integer and byte memory models."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Validate extension, pair copies, exclusive updates and post-index arithmetic without Rust."""
    programs = json.loads((ROOT / "rust/arm32-memory-fixtures/programs.json").read_text(encoding="utf-8"))
    checks = 0
    for line in (ROOT / "rust/arm32-memory-unit/cases.jsonl").read_text(encoding="utf-8").split("\n"):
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
        memory = bytes((i * 37 + arg["seed"] * 17 + 128) & 255 for i in range(96))
        actual = bytes.fromhex(result["memory"])
        if name.startswith("arm-strh-post-reg"):
            seed = [0, 1, 0x7fffffff, 0x80000000, 0xffffffff, 0x7fffffffffffffff, 0x8000000000000000, 0xffffffffffffffff][arg["seed"] % 8] & 0xffffffff
            taken = not name.endswith("conditional") or bool((arg["seed"] >> 1) & 1)
            expected = (0x1000 + (-seed if name.endswith("negative") else seed)) & 0xffffffff if taken else 0x1000
            assert int(result["registers"]["r11"][0]) == expected, (name, arg)
            checks += 1
        for op, width, signed in (("ldrb", 1, False), ("ldrh", 2, False), ("ldrsb", 1, True), ("ldrsh", 2, True)):
            if name in (f"arm-{op}-plain", f"thumb-{op}-plain"):
                expected = int.from_bytes(memory[16:16+width], "little", signed=signed) & 0xffffffff
                assert int(result["registers"]["r2"][0]) == expected, (name, arg)
                checks += 1
        if name.endswith("-pair-copy"):
            assert actual[24:32] == memory[16:24], (name, arg)
            assert int(result["registers"]["r11"][0]) == 0x1008
            checks += 2
        if name.endswith("-exclusive-success"):
            expected = (int.from_bytes(memory[16:20], "little") + 1) & 0xffffffff
            assert int.from_bytes(actual[16:20], "little") == expected
            assert result["registers"]["r0"][0] == "1"
            checks += 2
        if name.endswith("-exclusive-failure"):
            assert actual == memory
            assert result["registers"]["r0"][0] == "1"
            checks += 2
        if name.endswith("-packet"):
            expected = int.from_bytes(memory[16:17], "little", signed=True) + int.from_bytes(memory[18:20], "little")
            assert actual[24:26] == (expected & 0xffff).to_bytes(2, "little")
            assert actual[26] == expected & 255
            checks += 2
    assert checks > 500
    receipt = dict(passed=True, independent_checks=checks, scope="Integer sign/zero extension, byte packet stores, pair-copy bytes, repeated exclusive updates and conditional register post-index arithmetic; sealed native recordings only, no Rust results.")
    (ROOT / "rust/arm32-memory-integration/native-contracts.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(receipt)


if __name__ == "__main__":
    main()
