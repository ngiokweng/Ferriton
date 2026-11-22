"""Build source-derived AArch64 behavior cases for rust-anything."""

import ast
import json
import os
from pathlib import Path
import random


HERE = Path(__file__).resolve().parent
TRITON_ROOT = Path(os.environ.get("TRITON_ROOT", HERE.parents[2] / "Triton"))
FIXTURE = TRITON_ROOT / "src" / "testers" / "aarch64" / "unicorn_test_aarch64.py"


def ops_case(ops):
    return {"fn": "scenario", "args": [json.dumps({"ops": ops}, separators=(",", ":"))]}


def source_instructions():
    tree = ast.parse(FIXTURE.read_text(encoding="utf-8"))
    assignment = next(
        node
        for node in tree.body
        if isinstance(node, ast.Assign)
        and any(isinstance(target, ast.Name) and target.id == "CODE" for target in node.targets)
    )
    return [entry[0].hex() for entry in ast.literal_eval(assignment.value) if isinstance(entry, tuple)]


cases = [
    ops_case([{"op": "info"}]),
    ops_case(
        [
            {"op": "write", "name": "x0", "value": "0x1122334455667788"},
            {"op": "read", "name": "x0"},
            {"op": "read", "name": "w0"},
            {"op": "write", "name": "w0", "value": "0xaabbccdd"},
            {"op": "read", "name": "x0"},
            {"op": "write", "name": "xzr", "value": "0xffff"},
            {"op": "write", "name": "wzr", "value": "0xffff"},
            {"op": "read", "name": "xzr"},
            {"op": "read", "name": "wzr"},
            {"op": "write", "name": "spsr", "value": "0xffffffff"},
            *[{"op": "read", "name": name} for name in ("n", "z", "c", "v")],
            {"op": "write", "name": "c", "value": "0"},
            {"op": "read", "name": "spsr"},
            {"op": "write", "name": "q0", "value": "0x112233445566778899aabbccddeeff00"},
            *[{"op": "read", "name": name} for name in ("q0", "v0", "d0", "s0", "h0", "b0")],
            {"op": "write", "name": "d0", "value": "0x0102030405060708"},
            {"op": "read", "name": "q0"},
        ]
    ),
    ops_case(
        [
            {"op": "overlap", "a": a, "b": b}
            for a, b in (
                ("x0", "w0"), ("x0", "x1"), ("q0", "d0"), ("q0", "s0"),
                ("spsr", "n"), ("n", "n"), ("sp", "wsp"), ("xzr", "wzr"),
            )
        ]
    ),
    ops_case(
        [
            {"op": "mem_write", "address": "0x1000", "data": "1020304050607080"},
            {"op": "mem_defined", "address": "0x1000", "size": 8},
            {"op": "mem_read", "address": "0x1000", "size": 8},
            {"op": "mem_value", "address": "0x1000", "size": 8},
            {"op": "mem_defined", "address": "0x1000", "size": 8},
            {"op": "mem_clear", "address": "0x1002", "size": 3},
            {"op": "mem_read", "address": "0x1000", "size": 8},
            {"op": "mem_defined", "address": "0x1000", "size": 8},
            *[
                {"op": "mem_value_write", "address": hex(0x4000 + size * 0x100), "size": size,
                 "value": hex((1 << (size * 8)) - 1)}
                for size in range(1, 65)
            ],
            *[
                {"op": "mem_value", "address": hex(0x4000 + size * 0x100), "size": size}
                for size in range(1, 65)
            ],
            *[{"op": "mem_value", "address": "0x2000", "size": size} for size in (0, 65)],
            {"op": "mem_value_write", "address": "0x2000", "size": 1, "value": "0x100"},
        ]
    ),
    ops_case(
        [
            {"op": "callbacks"},
            {"op": "callbacks"},
            {"op": "write", "name": "x2", "value": "0x1234"},
            {"op": "read", "name": "x2"},
            {"op": "mem_write", "address": "0x3100", "data": "aabbccdd"},
            {"op": "mem_read", "address": "0x3100", "size": 4},
            {"op": "mem_value_write", "address": "0x3000", "size": 4, "value": "0xaabbccdd"},
            {"op": "mem_value", "address": "0x3000", "size": 4},
            {"op": "events"},
            {"op": "reset"},
            {"op": "events"},
            {"op": "read", "name": "x2"},
            {"op": "events"},
        ]
    ),
    ops_case(
        [
            {"op": "write", "name": "pc", "value": "0x4000"},
            {"op": "decode", "code": "0b02008b"},
        ]
        + [
            {"op": "decode", "address": "0x1000", "code": code}
            for code in ("20f44f38", "c0035fd6", "200080d2", "00000054", "200040f9", "1f2003d5", "20003bd5")
        ]
    ),
]

# Explicit metadata lookups make a bad register row easy to isolate; `info` still compares the
# complete 997-register table in one operation.
registers = json.loads((HERE / "data" / "spec.json").read_text(encoding="utf-8"))["registers"]
for start in range(0, len(registers), 64):
    cases.append(ops_case([{"op": "reg", "name": row["name"]} for row in registers[start:start + 64]]))
for start in range(0, len(registers), 32):
    ops = []
    for row in registers[start:start + 32]:
        bits = row["bits"]
        value = hex((1 << min(bits, 128)) - 1)
        ops.extend(
            [
                {"op": "write", "name": row["name"], "value": value},
                {"op": "read", "name": row["name"]},
            ]
        )
    cases.append(ops_case(ops))

# Reuse all bytes from Triton's official ARM64 CPU execution fixture. Decode is part of that
# processor path, and this corpus spans scalar, SIMD, system, memory, branch, and alias forms.
instructions = source_instructions()
for start in range(0, len(instructions), 64):
    cases.append(
        ops_case(
            [
                {"op": "decode", "address": "0x100000", "code": code}
                for code in instructions[start:start + 64]
            ]
        )
    )

# Seeded raw words exercise both decoded and rejected encodings beyond the hand-authored suite.
rng = random.Random(0xA64_1599)
fuzz_words = [rng.getrandbits(32).to_bytes(4, "little").hex() for _ in range(5000)]
for start in range(0, len(fuzz_words), 64):
    cases.append(
        ops_case(
            [
                {"op": "decode", "address": "0x100000", "code": code}
                for code in fuzz_words[start:start + 64]
            ]
        )
    )

cases.extend(
    [
        ops_case(
            [
                {"op": "reg", "name": "not_a_register"},
                {"op": "reg", "name": "X0"},
                {"op": "thumb", "value": True},
                {"op": "thumb", "value": False},
                {"op": "write", "name": "x0", "value": "0x10000000000000000"},
                {"op": "decode", "address": "0x1000", "code": "not-hex"},
                {"op": "decode", "address": "0x1000", "code": "0"},
                {"op": "decode", "address": "0x1000", "code": "gg"},
                {"op": "decode", "address": "0x1000", "code": "00 0"},
                {"op": "decode", "address": "0x1000", "code": "0 0"},
                {"op": "decode", "address": "0x1000", "code": " 00 "},
                {"op": "decode", "address": "0x1000", "code": "\t00\n"},
                {"op": "decode", "address": "0x1000", "code": ""},
                {"op": "decode", "address": "0x1000", "code": "ffffffff"},
                {"op": "decode", "address": "0x1000", "code": "20002038"},
                {"op": "decode", "address": "0x1000", "code": "20002078"},
                {"op": "decode", "address": "0x1000", "code": "e8e43bd5"},
                {"op": "decode", "address": "0x1000", "code": "2084224e"},
                {"op": "decode", "address": "0x1000", "code": "2084a24e"},
                {"op": "decode", "address": "0x1000", "code": "2084e24e"},
                {"op": "decode", "address": "0x1000", "code": "20f45f38"},
            ]
        )
    ]
)

path = HERE / "inputs.jsonl"
path.write_text("".join(json.dumps(case, separators=(",", ":")) + "\n" for case in cases), encoding="utf-8")
print(f"wrote {len(cases)} scenarios, {len(instructions)} fixture instructions, and {len(registers)} registers to {path}")
