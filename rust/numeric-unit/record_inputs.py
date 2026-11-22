"""Record native numeric values; no expected arithmetic is implemented here."""
import argparse
from collections import Counter
import json
from pathlib import Path
import random
import sys

HERE = Path(__file__).resolve().parent
UNARY = ("bv", "bvneg", "bvnot")
BINARY = ("bvadd", "bvsub", "bvmul", "bvand", "bvor", "bvxor", "bvnand",
          "bvnor", "bvxnor", "bvshl", "bvlshr", "bvashr", "bvudiv", "bvurem",
          "bvsdiv", "bvsrem", "bvsmod")
WIDTHS = (1, 2, 7, 8, 15, 16, 31, 32, 33, 63, 64, 65, 80, 127, 128,
          129, 255, 256, 257, 511, 512)


def op(name, width, a, b=None, **fields):
    result = {"op": name, "width": width, "a": str(a), **fields}
    if b is not None:
        result["b"] = str(b)
    return result


def cases():
    rows, groups, invalid, seen = [], Counter(), set(), set()

    def add(group, ops=None, raw=None, malformed=False):
        text = raw if raw is not None else json.dumps({"ops": ops}, separators=(",", ":"))
        if text in seen:
            return
        seen.add(text)
        if malformed:
            invalid.add(len(rows))
        rows.append({"fn": "scenario", "args": [text]})
        groups[group] += 1

    add("empty", [])
    for line in (HERE / "original-test-inputs.jsonl").read_text(encoding="utf-8").splitlines():
        add("captured-original-test-calls", raw=json.loads(line)["args"][0])
    for width in range(1, 513):
        mask, sign = (1 << width) - 1, 1 << (width - 1)
        ops = [op(name, width, a) for name in UNARY for a in (0, 1, sign, mask, (1 << 512) - 1)]
        ops += [op(name, width, a, b) for name in BINARY
                for a, b in ((mask, 0), (sign, mask), (mask, 2))]
        add("every-width", ops)
    for width in WIDTHS:
        mask, sign = (1 << width) - 1, 1 << (width - 1)
        values = sorted({0, 1, 2, max(0, sign - 1), sign, min(sign + 1, mask), mask - 1, mask})
        for a in values:
            for b in values:
                add("boundary-sign-cartesian", [op(name, width, a, b) for name in BINARY])
        for shift in (0, 1, width - 1, width, width + 1, 511, 512, 513,
                      (1 << 32) - 1, 1 << 32, (1 << 32) + 1,
                      (1 << 32) + width, 1 << 64, (1 << 512) - 1):
            add("shift-narrowing", [op(name, width, a, shift)
                for name in ("bvshl", "bvlshr", "bvashr") for a in values])
    rng = random.Random(0x4E554D45524943)
    for _ in range(384):
        width = rng.randrange(1, 513)
        a, b = rng.getrandbits(512), rng.getrandbits(512)
        add("seeded-full-512-bit-inputs", [op(name, width, a, b) for name in BINARY])
    for width in (0, 513, 514, (1 << 32) - 1):
        add("native-invalid-width", [op(name, width, 0, 1) for name in UNARY + BINARY])
        add("native-invalid-right-width", [op(name, 8, 1, 2, right_width=width) for name in BINARY])
    for left, right in ((1, 2), (8, 16), (32, 64), (511, 512), (512, 1)):
        add("native-width-mismatch", [op(name, left, 1, 2, right_width=right) for name in BINARY])
        add("native-or-retains-upper-bits", [op("bvor", left, 1, (1 << right) - 1, right_width=right)])
    add("signed-512-intermediate-overflow", [op("bvsmod", 512, a, b)
        for a in (2, 3, (1 << 511) - 2, 1 << 511, (1 << 512) - 3)
        for b in ((1 << 511) - 1, 1 << 511, (1 << 511) + 1)])
    for text in ("", "null", "false", "0", "[]", "{}", "{", '{"ops":null}',
                 '{"ops":[null]}', '{"ops":[{}]}', '{"ops":"bv"}'):
        add("malformed-json", raw=text, malformed=True)
    for field, values in (
        ("op", (None, True, 1, [], {}, "unknown", "bv\x00", "\ud800")),
        ("width", (None, True, -1, 1.0, "8", [], {}, 1 << 32)),
        ("right_width", (None, False, -1, 8.0, "8", [], {}, 1 << 32)),
        ("a", (None, True, 1, -1, [], {}, "", "-1", "1.0", " 1", "+1", "١", str(1 << 512), "0" * 156)),
        ("b", (None, True, 1, [], {}, "", "-1", "0xff", "\ud800")),
    ):
        for value in values:
            bad = op("bvadd", 8, 1, 2)
            bad[field] = value
            add("strict-fields", [op("bv", 8, 1), bad], malformed=True)
    for field in ("op", "width", "a", "b"):
        bad = op("bvadd", 8, 1, 2)
        del bad[field]
        add("missing-field", [bad], malformed=True)
    for extra in ('NaN', 'Infinity', '"\\ud800"', '[' * 200 + '0' + ']' * 200):
        add("ignored-fields", raw='{"ops":[{"op":"bv","width":8,"a":"000255"}],"ignored":' + extra + '}')
    add("duplicate-keys", raw='{"ops":null,"ops":[{"op":"wrong","op":"bv","width":8,"a":"255"}]}')
    add("negative-zero", raw='{"ops":[{"op":"bv","width":-0,"a":"0"}]}')
    add("deep-json", raw='{"ops":[],"ignored":' + '[' * 1500 + '0' + ']' * 1500 + '}')
    return rows, invalid, groups


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    rows, invalid, groups = cases()
    if args.check:
        sys.path.insert(0, str(HERE.parent / "reference"))
        from numeric import scenario
        operations, errors, widths = Counter(), Counter(), set()
        for index, row in enumerate(rows):
            left = scenario(*row["args"])
            assert left == scenario(*row["args"]), ("unstable original", index)
            value = json.loads(left)
            if index in invalid:
                assert value == "invalid request", (index, value)
                continue
            assert isinstance(value, list), index
            for request, result in zip(json.loads(row["args"][0])["ops"], value, strict=True):
                operations[request["op"]] += 1
                if "error" in result:
                    errors[result["error"]] += 1
                else:
                    widths.add(result["width"])
        assert widths == set(range(1, 513))
        report = {"scenario_count": len(rows), "invalid_requests": len(invalid),
                  "groups": dict(groups), "operations": dict(operations),
                  "native_operations": sum(operations.values()), "widths_covered": len(widths),
                  "errors": dict(errors), "oracle_runs_per_case": 2}
        (HERE / "input-validation.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    (HERE / "inputs.jsonl").write_text("".join(json.dumps(row) + "\n" for row in rows), encoding="utf-8")
    print(json.dumps({"scenarios": len(rows), "groups": dict(groups), "checked_twice": args.check}, indent=2))


if __name__ == "__main__":
    main()
