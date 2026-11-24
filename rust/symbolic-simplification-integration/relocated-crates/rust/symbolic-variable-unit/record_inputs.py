"""Generate native SymbolicVariable characterization workloads.

Only the original native class supplies outputs; these inputs do not encode a
replacement implementation or include SymbolicEngine factory/solver behavior.
"""

import argparse
from collections import Counter
import json
from pathlib import Path
import random
import sys


HERE = Path(__file__).resolve().parent
U32_MAX = (1 << 32) - 1
U64_MAX = (1 << 64) - 1


def new(kind=2, origin=0, identity=0, size=1, alias=""):
    return {"op": "new", "kind": kind, "origin": origin, "id": identity,
            "size": size, "alias": alias}


def op(name, value=None):
    result = {"op": name}
    if name in ("alias", "comment"):
        result["value"] = value
    return result


def request(operations):
    # ASCII escaping also keeps malformed surrogate test inputs writable in UTF-8.
    return json.dumps({"ops": operations}, separators=(",", ":"))


def build_cases():
    """Return input rows plus provenance groups and malformed-request indexes."""
    rows = []
    groups = Counter()
    invalid_indexes = []
    seen = set()

    def add(group, operations=None, raw=None, invalid=False):
        value = raw if raw is not None else request(operations)
        if value in seen:
            return
        seen.add(value)
        if invalid:
            invalid_indexes.append(len(rows))
        rows.append({"fn": "scenario", "args": [value]})
        groups[group] += 1

    for operations in ([], [op("snapshot")], [op("restore")],
                       [op("save")], [op("self_assign")], [op("reset")]):
        add("initial-and-slot-operations", operations)

    # Every legal bit width in every legal native variable kind, with a copy.
    for kind in range(3):
        for size in range(1, 513):
            add("all-widths-and-kinds", [
                new(kind, origin=0x1000 + size, identity=size - 1, size=size),
                op("save"),
            ])

    # Constructor errors must leave both existing objects untouched; repeated
    # failures must not allocate identities inside this caller-supplied-id class.
    for kind in range(3):
        for size in (0, 513, 514, (1 << 31) - 1, 1 << 31, U32_MAX):
            add("constructor-errors-and-recovery", [
                new(kind, 0xDEADBEEF, 93, 64, "kept"),
                op("comment", "before failure"), op("save"),
                new(kind, U64_MAX, U64_MAX, size, "discarded"),
                op("snapshot"), op("restore"),
                new(kind, 1, 3, 1, "recovered"),
            ])

    boundaries = (0, 1, 2, (1 << 31) - 1, 1 << 31, (1 << 32) - 1,
                  1 << 32, (1 << 53) - 1, 1 << 53, (1 << 63) - 1,
                  1 << 63, U64_MAX - 1, U64_MAX)
    for kind in range(3):
        for value in boundaries:
            add("native-id-boundaries", [
                new(kind, 0x8000000000000000, value, 32, "id"),
                op("comment", "identity is caller supplied"), op("save"),
                op("reset"), op("restore"),
            ])
            add("native-origin-boundaries", [
                new(kind, value, 19, 512, "origin"), op("save"),
                op("alias", "independent"), op("comment", "changed"),
                op("restore"),
            ])

    # Equal ids with different metadata compare neither way. Changing all other
    # fields independently must not alter the less-than relation.
    for saved_id, current_id in (
        (0, 0), (0, 1), (1, 0), (1, 1),
        (U64_MAX, 0), (0, U64_MAX), (U64_MAX, U64_MAX),
        ((1 << 63) - 1, 1 << 63), (1 << 63, (1 << 63) - 1),
    ):
        for kind in range(3):
            add("ordering-and-duplicate-identities", [
                new(0, 7, saved_id, 512, "saved"), op("save"),
                new(kind, 99, current_id, 1, "current"),
                op("alias", "zzzz"), op("comment", "unrelated to ordering"),
                op("self_assign"),
            ])

    texts = (
        "", "a", "SymVar_0", "alias:64", "0", " leading and trailing ",
        "\"quote\" \\slash / semicolon; colon:", "line1\nline2\r\n\tend",
        "\x00", "before\x00after", "\x01\x08\x1f\x7f",
        "符號變數", "🙂🚀", "é", "e\u0301", "İıſK", "a\u200db\u200cc",
        "\u2028\u2029", "\uffff", "\U0010ffff", "x" * 4096,
        "變🙂\x00" * 512,
    )
    for index, text in enumerate(texts):
        for kind in range(3):
            add("string-construction-mutation-copy", [
                new(kind, 0x1000, index, 64, text),
                op("comment", text), op("save"),
                op("alias", "replacement"), op("comment", "changed"),
                op("self_assign"), op("restore"), op("alias", ""),
                op("snapshot"),
            ])
            add("string-setters-independent", [
                new(kind, index, 100 + index, 8, "original"),
                op("alias", text), op("comment", "comment"),
                op("comment", text), op("alias", ""),
                op("save"), op("reset"), op("restore"),
            ])

    # Preserve metadata coverage patterns from test_symbolic_variable.py without
    # depending on its x86 fixture, factory allocator, solver or register state.
    add("original-metadata-test-patterns", [
        new(2, 0, 0, 8), op("comment", "test v0"), op("save"),
        new(2, 0, 1, 16), op("comment", "test v1"),
        new(2, 0, 2, 32, "v2"), op("alias", ""),
        new(2, 0, 3, 32), op("alias", "v3"),
        op("self_assign"), op("restore"),
    ])

    rng = random.Random(0x53594D564152)
    short_texts = texts[:20]
    for _ in range(180):
        operations = []
        for _ in range(32):
            action = rng.randrange(10)
            if action < 3:
                size = (rng.randrange(1, 513) if action < 2
                        else rng.choice((0, 513, 514, U32_MAX)))
                operations.append(new(
                    rng.randrange(3), rng.getrandbits(64), rng.getrandbits(64),
                    size, rng.choice(short_texts)))
            elif action < 5:
                operations.append(op(("alias", "comment")[action - 3],
                                     rng.choice(short_texts)))
            else:
                operations.append(op(("snapshot", "save", "restore",
                                      "self_assign", "reset")[action - 5]))
        add("seeded-stateful-sequences", operations)

    # Invalid transport inputs are separate from valid requests whose original
    # constructors throw. Validation is all-or-nothing before any native call.
    for raw in ("", " ", "null", "true", "false", "0", "1.0", '"text"',
                "[]", "{}", "{", "{\"ops\":", '{"ops":null}',
                '{"ops":{}}', '{"ops":"snapshot"}', '{"ops":[null]}',
                '{"ops":[{}]}', '{"ops":["snapshot"]}',
                '{"ops":[{"op":[]}]}', '{"ops":[{"op":true}]}',
                '{"ops":[{"op":"unknown"}]}'):
        add("malformed-requests", raw=raw, invalid=True)

    malformed_values = (None, True, False, "1", "", 1.0, [], {})
    field_limits = {"kind": 2, "origin": U64_MAX, "id": U64_MAX, "size": U32_MAX}
    for field, maximum in field_limits.items():
        for bad in (*malformed_values, -1, maximum + 1, -(1 << 80), 1 << 80):
            operation = new()
            operation[field] = bad
            add("invalid-constructor-fields", [operation], invalid=True)
            add("whole-request-prevalidation", [
                new(1, 99, 43, 32, "must not execute"), operation,
            ], invalid=True)
        operation = new()
        del operation[field]
        add("missing-constructor-fields", [operation], invalid=True)

    for field in ("alias",):
        for bad in (*malformed_values[:3], 0, 1, 1.0, [], {}):
            operation = new()
            operation[field] = bad
            add("invalid-constructor-strings", [operation], invalid=True)
        operation = new()
        del operation[field]
        add("missing-constructor-fields", [operation], invalid=True)

    for name in ("alias", "comment"):
        for bad in (None, True, False, 0, -1, 1.0, [], {}):
            add("invalid-setter-strings", [op(name, bad)], invalid=True)
            add("whole-request-prevalidation", [op("save"), op(name, bad)], invalid=True)
        add("missing-setter-values", [{"op": name}], invalid=True)

    for text in ("\ud800", "\udfff", "left\ud800right", "\udc00\ud800"):
        operation = new(alias=text)
        add("invalid-lone-surrogates", [operation], invalid=True)
        for name in ("alias", "comment"):
            add("invalid-lone-surrogates", [op(name, text)], invalid=True)
            add("whole-request-prevalidation", [new(), op(name, text)], invalid=True)

    # Python JSON accepts -0 as an integer and ignores extra fields even when
    # they contain values a strict Rust JSON parser rejects.
    for field in ("kind", "origin", "id", "size"):
        text = request([new()]).replace('"' + field + '":' + ("2" if field == "kind" else "1" if field == "size" else "0"), '"' + field + '":-0')
        add("python-json-negative-zero", raw=text)
    for value in ('NaN', 'Infinity', '-Infinity', '1e400', '1' + '0' * 400,
                  '"\\ud800"', '[' * 200 + '0' + ']' * 200):
        add("python-json-ignored-values", raw='{"ops":[],"ignored":' + value + '}')
        add("python-json-ignored-values", raw='{"ops":[{"op":"snapshot","ignored":' + value + '}]}')
    add("python-json-duplicate-keys", raw='{"ops":null,"ops":[{"op":"unknown","op":"snapshot"}]}')
    return rows, dict(groups), invalid_indexes


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true",
                        help="Run every request twice against the native original before writing.")
    args = parser.parse_args()
    rows, groups, invalid_indexes = build_cases()
    if args.check:
        sys.path.insert(0, str(HERE.parent / "reference"))
        from symbolic_variable import scenario

        invalid_set = set(invalid_indexes)
        observed_errors = Counter()
        operations = 0
        for index, row in enumerate(rows):
            left = scenario(*row["args"])
            right = scenario(*row["args"])
            if left != right:
                raise RuntimeError(f"unstable native scenario {index}")
            decoded = json.loads(left)
            if index in invalid_set:
                if decoded != "invalid request":
                    raise AssertionError(f"malformed scenario {index} was accepted")
            else:
                if not isinstance(decoded, list):
                    raise AssertionError(f"valid scenario {index} was rejected: {decoded!r}")
                operations += len(decoded)
                observed_errors.update(row["error"] for row in decoded if "error" in row)
        report = {"scenario_count": len(rows), "groups": groups,
                  "invalid_request_count": len(invalid_indexes),
                  "native_operation_count": operations, "oracle_runs_per_case": 2,
                  "native_errors": dict(observed_errors)}
        (HERE / "input-validation.json").write_text(
            json.dumps(report, indent=2) + "\n", encoding="utf-8")
    (HERE / "inputs.jsonl").write_text(
        "".join(json.dumps(row) + "\n" for row in rows), encoding="utf-8")
    print(json.dumps({"scenario_count": len(rows), "groups": groups,
                      "invalid_request_count": len(invalid_indexes),
                      "oracle_checked_twice": args.check}, indent=2))


if __name__ == "__main__":
    main()
