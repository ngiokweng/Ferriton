"""Record native property transitions, including state retained after exceptions."""
import json
import random
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "reference"))
from arm_operands import scenario


def case(ops):
    return {"fn": "scenario", "args": [json.dumps({"ops": ops}, separators=(",", ":"))]}


def op(name, value):
    return {"op": name, "value": value}


def main():
    cases = [case([]), case([{"op": "snapshot"}]), case([{"op": "restore"}])]
    for name, maximum in (("shift_type", 10), ("extend_type", 8), ("vas_type", 14)):
        for value in range(16):
            cases.append(case([op(name, maximum), op(name, value), {"op": "snapshot"}]))
    destinations = [*range(132), (1 << 31)-1, 1 << 31, (1 << 32)-65, (1 << 32)-1]
    for extend in range(9):
        for destination in destinations:
            cases.append(case([op("extend_type", 1), op("extended_size", 64),
                               op("extend_type", extend), op("extended_size", destination),
                               {"op": "save"}, {"op": "reset"}, {"op": "restore"}]))
    for immediate in (0, 1, 31, 32, 63, 64, 255, (1 << 31), (1 << 32)-1):
        for register in (0, 1, 1285, 1298, 1300, 1305):
            cases.append(case([op("shift_immediate", immediate), op("shift_register", register),
                               op("shift_type", 0), {"op": "save"}, {"op": "reset"},
                               {"op": "restore"}]))
    for index in (-(1 << 31), -65536, -2, -1, 0, 1, 15, 16, (1 << 31)-1):
        cases.append(case([op("vector_index", index), op("subtracted", True),
                           {"op": "save"}, op("vector_index", 7), op("subtracted", False),
                           {"op": "restore"}]))
    rng = random.Random(0xA64A32)
    for _ in range(150):
        operations = []
        for _ in range(40):
            kind = rng.randrange(12)
            if kind < 3:
                operations.append(op(("shift_type", "extend_type", "vas_type")[kind], rng.randrange(16)))
            elif kind == 3:
                operations.append(op("extended_size", rng.choice(destinations)))
            elif kind == 4:
                operations.append(op("shift_immediate", rng.getrandbits(32)))
            elif kind == 5:
                operations.append(op("shift_register", rng.randrange(1306)))
            elif kind == 6:
                operations.append(op("vector_index", rng.randrange(-(1 << 31), 1 << 31)))
            elif kind == 7:
                operations.append(op("subtracted", bool(rng.randrange(2))))
            else:
                operations.append({"op": ("save", "restore", "reset", "snapshot")[kind-8]})
        cases.append(case(operations))
    invalid = ["", "null", "[]", "{}", '{"ops":null}', '{"ops":{}}', '{"ops":[null]}',
               '{"ops":[{}]}', '{"ops":["snapshot"]}', '{"ops":[{"op":[]}]}',
               '{"ops":[{"op":"unknown"}]}']
    for name in ("shift_type", "extend_type", "vas_type", "shift_immediate",
                 "shift_register", "extended_size", "vector_index", "subtracted"):
        for value in (-4294967297, -2147483649, -1, 16, 1306, 2147483648, 4294967296,
                      None, "1", True, 1.0, [], {}):
            invalid.append(json.dumps({"ops": [op(name, value)]}))
    # Validation must finish before the original is called, even after valid operations.
    invalid.append(json.dumps({"ops": [op("shift_type", 1), op("vas_type", 16)]}))
    cases.extend({"fn": "scenario", "args": [request]} for request in invalid)
    for index, row in enumerate(cases):
        left = scenario(*row["args"])
        right = scenario(*row["args"])
        if left != right:
            raise RuntimeError(f"unstable native scenario {index}")
    (HERE / "inputs.jsonl").write_text("".join(json.dumps(row) + "\n" for row in cases), encoding="utf-8")
    print(f"{len(cases)} workload scenarios passed twice against the native original")


if __name__ == "__main__":
    main()
