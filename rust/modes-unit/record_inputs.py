"""Generate native Modes workloads; obtain all expected outputs from C++."""

import argparse
from collections import Counter
import json
from pathlib import Path
import random
import sys

HERE = Path(__file__).resolve().parent


def op(name, **fields):
    return {"op": name, **fields}


def build_cases():
    rows, invalid, groups, seen = [], set(), Counter(), set()

    def add(group, operations=None, raw=None, malformed=False):
        text = raw if raw is not None else json.dumps({"ops": operations}, separators=(",", ":"))
        if text in seen:
            return
        seen.add(text)
        if malformed:
            invalid.add(len(rows))
        rows.append({"fn": "scenario", "args": [text]})
        groups[group] += 1

    for operations in ([], [op("snapshot")], [op("restore")], [op("save")],
                       [op("self_assign")], [op("reset")], [op("clear")]):
        add("initial-state", operations)

    # Every possible set of declared flags is observed and copied in both ways.
    # Empty copies must stay empty, while reset must restore only the PC default.
    for bits in range(1 << 12):
        operations = [op("clear")]
        operations += [op("set", mode=mode, flag=True) for mode in range(12) if bits & (1 << mode)]
        operations += [op("save"), op("self_assign"), op("reset"), op("restore"),
                       op("clear"), op("restore")]
        add("all-subsets-and-native-copies", operations)

    for mode in range(12):
        add("queries-and-idempotent-toggles", [
            op("query", mode=mode), op("set", mode=mode, flag=True),
            op("set", mode=mode, flag=True), op("query", mode=mode),
            op("save"), op("set", mode=mode, flag=False),
            op("set", mode=mode, flag=False), op("query", mode=mode),
            op("restore"), op("query", mode=mode), op("clear"), op("query", mode=mode),
        ])
        for other in range(12):
            add("pairwise-flag-independence", [
                op("clear"), op("set", mode=mode, flag=True), op("save"),
                op("set", mode=other, flag=True), op("set", mode=mode, flag=False),
                op("query", mode=other), op("restore"), op("query", mode=mode),
            ])

    rng = random.Random(0x4D4F444553)
    for _ in range(128):
        operations = []
        for _ in range(64):
            action = rng.randrange(12)
            if action < 4:
                operations.append(op("set", mode=rng.randrange(12), flag=bool(rng.getrandbits(1))))
            elif action < 6:
                operations.append(op("query", mode=rng.randrange(12)))
            else:
                operations.append(op(("snapshot", "save", "restore", "self_assign", "reset", "clear")[action - 6]))
        add("seeded-stateful-sequences", operations)

    for text in ("", " ", "null", "false", "0", '"text"', "[]", "{}", "{",
                 '{"ops":null}', '{"ops":{}}', '{"ops":"clear"}',
                 '{"ops":[null]}', '{"ops":[{}]}', '{"ops":["clear"]}'):
        add("malformed-protocol", raw=text, malformed=True)
    for name in (None, False, 0, [], {}, "unknown", "clear\x00", "模式", "\ud800"):
        add("invalid-operation-names", [op(name)], malformed=True)
    for name in ("set", "query"):
        for value in (None, False, True, -1, 12, 13, 1 << 32, 1 << 64, -(1 << 80),
                      1.0, 0.0, "0", [], {}):
            bad = op(name, mode=value, flag=True)
            add("invalid-mode-ids", [bad], malformed=True)
            add("whole-request-prevalidation", [op("clear"), bad], malformed=True)
        add("missing-mode", [op(name, flag=True)], malformed=True)
    for value in (None, 0, 1, -1, 1.0, "true", [], {}):
        bad = op("set", mode=0, flag=value)
        add("strict-bool-flags", [bad], malformed=True)
        add("whole-request-prevalidation", [op("save"), bad], malformed=True)
    add("missing-flag", [op("set", mode=0)], malformed=True)

    for value in ('NaN', 'Infinity', '-Infinity', '1e400', '1' + '0' * 400,
                  '"\\ud800"', '[' * 200 + '0' + ']' * 200):
        add("ignored-json-fields", raw='{"ops":[{"op":"snapshot","ignored":' + value + '}]}')
    add("python-json-negative-zero", raw='{"ops":[{"op":"set","mode":-0,"flag":true}]}')
    add("duplicate-json-keys", raw='{"ops":null,"ops":[{"op":"unknown","op":"clear"}]}')
    add("deep-ignored-json", raw='{"ops":[],"ignored":' + '[' * 1500 + '0' + ']' * 1500 + '}')
    return rows, invalid, dict(groups)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    rows, invalid, groups = build_cases()
    if args.check:
        sys.path.insert(0, str(HERE.parent / "reference"))
        from modes import scenario
        operations = 0
        states = set()
        actions = Counter()
        for index, row in enumerate(rows):
            left = scenario(*row["args"])
            assert left == scenario(*row["args"]), ("unstable original", index)
            result = json.loads(left)
            if index in invalid:
                assert result == "invalid request", index
                continue
            assert isinstance(result, list), index
            operations += len(result)
            actions.update(operation["op"] for operation in json.loads(row["args"][0])["ops"])
            states.update(tuple(item["state"]) for item in result)
        assert len(states) == 4096
        report = {"scenario_count": len(rows), "groups": groups, "invalid_request_count": len(invalid),
                  "native_operation_count": operations, "distinct_flag_subsets": len(states),
                  "operations": dict(actions), "oracle_runs_per_case": 2, "native_errors": []}
        (HERE / "input-validation.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    (HERE / "inputs.jsonl").write_text("".join(json.dumps(row) + "\n" for row in rows), encoding="utf-8")
    print(json.dumps({"scenarios": len(rows), "invalid": len(invalid), "groups": groups,
                      "checked_twice": args.check}, indent=2))


if __name__ == "__main__":
    main()
