"""Generate bounded block-decoding requests and check source-derived outer-loop rules."""

from copy import deepcopy
import itertools
import json

ARCHES = ("arm32", "thumb", "aarch64", "unconfigured")
STARTS = (0, 0x1000, 2**64 - 2, 2**32 - 1, 2**32, 2**64 - 1)
MASK = 2**64 - 1


def canonical(value):
    """Return a stable JSON request string for the supplied fixture object."""
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def workloads():
    """Yield unique coverage-selected requests spanning every supported fixture dimension."""
    requests = set()
    for arch, program, address, seed in itertools.product(ARCHES, range(11), range(6), range(2)):
        requests.add(canonical(dict(arch=arch, program=program, address=address, callback=0,
                                    entry=0, seed=seed, explicit=1)))
    for arch, program, callback, entry in itertools.product(ARCHES[:3], range(11), range(1, 5), range(3)):
        for address in {0, (program + callback + entry) % 6}:
            requests.add(canonical(dict(arch=arch, program=program, address=address,
                                        callback=callback, entry=entry, seed=1, explicit=1)))
    for arch, program, entry in itertools.product(ARCHES, range(11), range(3)):
        requests.add(canonical(dict(arch=arch, program=program, address=0, callback=3,
                                    entry=entry, seed=1, explicit=0)))
    for text in sorted(requests):
        yield json.loads(text)


def invalid_requests():
    """Yield malformed, mistyped and out-of-domain adapter requests."""
    yield from ("", "null", "[]", "true", "1", '"text"', "{", "NaN", "Infinity")
    base = dict(arch="arm32", program=0, address=0, callback=0, entry=0, seed=0, explicit=1)
    for key in base:
        yield canonical({name: value for name, value in base.items() if name != key})
        for value in (None, True, False, "0", [], {}, -1, 0.0, 999999999999999999999):
            yield canonical(base | {key: value})
    for key, value in (("arch", "ARM32"), ("arch", "😀"), ("program", 11), ("address", 6),
                       ("callback", 5), ("entry", 3), ("seed", 2), ("explicit", 2), ("extra", 0)):
        yield canonical(base | {key: value})


def validate(request, rows):
    """Check loop-visible invariants and return the number of explicit assertions.

    Decoded metadata and late conversion failures remain native regression data.
    A separate native single-decoder composition checks complete output equality.
    """
    checks = 0

    def check(condition, label):
        nonlocal checks
        assert condition, (request, label)
        checks += 1

    check(isinstance(rows, list), "observer rows")
    groups, events = {}, []
    active = None
    for row in rows:
        if row[0] == "block":
            active = (row[1], row[2])
            check(active not in groups, "unique block snapshot")
            groups[active] = dict(header=row, items=[], thumbs=[])
        elif row[0] == "item":
            groups[active]["items"].append(row[2])
        elif row[0] == "slot-thumb":
            groups[active]["thumbs"].append(row[3])
        else:
            events.append(row)
    check(set(groups) == {(step, label) for step in range(2) for label in ("before", "after")},
          "both repeated calls retained")
    previous = None
    for step in range(2):
        before, after = groups[step, "before"], groups[step, "after"]
        statuses = [row for row in events if row[:2] == ["status", step]]
        check(len(statuses) == 1, "one result per call")
        status = statuses[0]
        check(type(status[2]) is bool and isinstance(status[3], str), "result types")
        check(status[2] == (status[3] == ""), "result/error consistency")
        count = before["header"][3]
        check(count == after["header"][3] == len(before["items"]) == len(after["items"]), "stable live vector size")
        check(len(before["thumbs"]) == len(after["thumbs"]) == count, "initialized slot observations")
        if previous is not None:
            check(before["items"] == previous["items"], "retry retains item mutations")
            check(before["thumbs"] == previous["thumbs"], "retry retains slot Thumb")
            check(before["header"][5:] == previous["header"][5:], "retry retains CPU state")
        if step == 0:
            for index, item in enumerate(before["items"]):
                check(item["address"] == str(0x9000 + index * 0x123), "nonzero discontiguous seed addresses")
                check(before["thumbs"][index] == (index % 2 == 0), "explicit initialized Thumb")
                check(item["thread"] == (37 if request["seed"] else 0), "seed payload selection")
        for old, new in zip(before["items"], after["items"]):
            for field in ("thread", "loads", "stores", "reads", "writes", "immediates", "undefined", "expressions"):
                check(old[field] == new[field], "retained " + field)
            check(len(new["buffer"]) == 16, "complete physical opcode tail")
            check(int(new["next"]) == (int(new["address"]) + new["size"]) & MASK, "wrapped next address")
        if request["arch"] == "unconfigured":
            check(status[2:] == [False, "Context::checkArchitecture(): You must define an architecture."], "architecture guard")
            check(before == after | {"header": before["header"]}, "architecture guard precedes block mutation")
        elif count == 0:
            check(status[2] and not [row for row in events if row[1] == step and row[0] in ("register", "mutation")],
                  "configured empty block succeeds without PC callback")
        elif status[2]:
            cursor = STARTS[request["address"]] if request["explicit"] else 0
            for item in after["items"]:
                expected = cursor if cursor else int(item["pc"])
                check(int(item["address"]) == expected, "caller cursor vs PC fallback label")
                cursor = (cursor + item["size"]) & MASK
        if request["arch"] != "unconfigured" and request["program"] == 10:
            expected = deepcopy(before["items"])
            expected[0]["address"] = str(STARTS[request["address"]] if request["explicit"] else 0)
            expected[0]["next"] = expected[0]["address"]
            expected[0]["printed"] = f'0x{int(expected[0]["address"]):x}: {expected[0]["text"] or "<not disassembled>"}'
            check(after["items"] == expected, "first zero-size failure changes only its assigned address")
            check(after["thumbs"] == before["thumbs"], "size guard precedes Thumb mutation")
            check(not status[2] and "Opcode and opcodeSize must be definied." in status[3], "exact size diagnostic spelling")
        previous = after
    return checks
