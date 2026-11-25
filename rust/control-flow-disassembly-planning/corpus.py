"""Generate finite stop-decoding fixtures and check source-derived observable invariants."""

import itertools
import json

ARCHES = ("arm32", "thumb", "aarch64", "unconfigured")
FIELDS = ("program", "address", "callback", "entry")
LIMITS = (17, 5, 13, 3)
STARTS = (0x1000, 0, 2**64 - 2, 2**32 - 1, 2**32)
MASK = 2**64 - 1
UNCONFIGURED = "Context::checkArchitecture(): You must define an architecture."


def canonical(value):
    """Return compact sorted JSON for a fixture request."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def workloads():
    """Yield base program/boundary cases and selected callback/entry combinations."""
    values = set(itertools.product(ARCHES, range(17), range(5), (0,), (0,)))
    values.update(itertools.product(ARCHES[:3], range(17), (0, 1), range(1, 13), range(3)))
    values.update(itertools.product(ARCHES[:3], (0, 12, 13, 14, 16), (2, 3, 4), (1, 3, 9, 11), (0,)))
    values.update(itertools.product(("unconfigured",), (0, 4, 12), (0,), range(13), range(3)))
    for row in sorted(values):
        yield dict(zip(("arch", *FIELDS), row))


def invalid_requests():
    """Yield malformed, recursive, exact-type and strict-domain transport traps."""
    yield from ("", "null", "[]", "true", "1", '"text"', "{", "NaN", "Infinity", "[" * 1100)
    base = dict(arch="arm32", program=0, address=0, callback=0, entry=0)
    for key in base:
        yield canonical({name: value for name, value in base.items() if name != key})
        for value in (None, True, False, "0", [], {}, -1, 0.0, 999999999999999999999):
            yield canonical(base | {key: value})
    for key, value in (("arch", "ARM32"), ("arch", "\ud800"), ("program", 17), ("address", 5),
                       ("callback", 13), ("entry", 3), ("extra", 0)):
        yield canonical(base | {key: value})


def initial_memory(arch, program, start):
    """Return the fixture's sparse byte map, derived only from its literal programs."""
    nop = ("00f020e3", "00bf", "1f2003d5")[arch]
    branch = ("000000ea", "00e0", "00000014")[arch]
    ret = ("1eff2fe1", "00bd", "c0035fd6")[arch]
    programs = (nop * 3, branch + nop + ret, "ffffffff", nop + "ffffffff", "", nop[:2], nop, nop[:-2],
                ("04001fe500f020e3", "0cbf002001200020", "200040f91f2003d5")[arch],
                ("100a00ee00f020e3", "08bf08bf002000bf", "000080f91f2003d5")[arch],
                ret + nop, nop * 6, nop + branch + "ffffffff", nop + ret + "ffffffff",
                "0cbf00bd002000bf" if arch == 1 else nop + ret + nop,
                "0cbf00e0002000bf" if arch == 1 else nop + branch + nop,
                ("000000ebffffffff", "00f000f8ffffffff", "00000094ffffffff")[arch])
    memory = {(start + i) & MASK: byte for i, byte in enumerate(bytes.fromhex(programs[program]))}
    if program == 6:
        memory.update({(start + 2 * len(bytes.fromhex(nop)) + i) & MASK: byte
                       for i, byte in enumerate(bytes.fromhex(nop))})
    return memory


def validate(request, rows):
    """Check complete result shape, cursor/stop/fetch sequencing, callback state and retries.

    Native decoding and IT progression remain regression data; a separate native composition
    compares every complete row. This checker derives orchestration rules, not a decoder.
    """
    arch = ARCHES.index(request["arch"])
    action, route = request["callback"], request["entry"]
    start = STARTS[request["address"]]
    memory = initial_memory(arch, request["program"], start) if arch < 3 else {}
    pc, thumb = (0x4000 if arch < 3 else 0), arch == 1
    changed = sticky_memory = sticky_register = False
    reads = checks = cursor = 0

    def check(condition, label):
        nonlocal checks
        assert condition, (request, label)
        checks += 1

    def memory_state(row, step):
        check(row[:2] == ["memory-state", step], "memory state row")
        expected = [[(start + i) & MASK, (start + i) & MASK in memory,
                     memory.get((start + i) & MASK, 0)] for i in range(32)]
        check(row[2] == expected, "exact sparse memory and byte values")

    for step in range(2):
        check(rows[cursor] == ["state", step, thumb, pc], "CPU state persists across calls")
        cursor += 1
        if arch < 3:
            memory_state(rows[cursor], step)
            cursor += 1
        end = cursor
        while rows[end][0] != "state":
            end += 1
        section = rows[cursor:end]
        cursor = end
        results = [row for row in section if row[0] == "result"]
        check(len(results) == 1, "one outer result")
        result = results[0]
        items = [row[2] for row in section if row[0] == "instruction"]
        check(result[:2] == ["result", step], "result step")
        check(result[3] == len(items) and result[2] == (result[4] == ""), "result cardinality/error")
        check(all(row[1] == step for row in section), "ordered step membership")
        if arch == 3:
            check(section == [["result", step, False, 0, UNCONFIGURED]], "guard before any access")
        else:
            entries = [row for row in section if row[0] == "entry"]
            exits = [row for row in section if row[0] == "exit"]
            check(entries == ([["entry", step, "memory" if route == 1 else "register"]] if route else []), "entry route")
            check(exits == ([["exit", step]] if route else []), "scoped exit after caught error")
            callbacks = [row for row in section if row[0] == "memory"]
            registers = [row for row in section if row[0] == "register"]
            check(not callbacks if route == 1 or sticky_memory or not action else True, "memory suppression")
            check(not registers if route == 2 or sticky_register or not action else True, "register suppression")
            captured, current, fetch_start, pending = [], [], start, None
            fetch_count = 0

            def flush():
                nonlocal pending, current
                if pending is not None:
                    current.append(memory.get(pending, 0))
                    pending = None
                if len(current) == 16:
                    captured.append((fetch_start, current))
                    current = []

            for row in section:
                kind = row[0]
                if kind not in ("patch", "mid-patch", "clear", "mode", "descriptor"):
                    flush()
                if kind == "memory":
                    if fetch_count % 16 == 0:
                        if fetch_count:
                            delta = (row[2] - fetch_start) & MASK
                            check(delta in (2, 4), "finite decoded fetch stride")
                        fetch_start = row[2]
                        check(fetch_start in memory, "defined-start guard precedes fetch")
                    check(row[2:] == [(fetch_start + fetch_count % 16) & MASK, 1, thumb, pc], "ordered byte callback")
                    reads += 1
                    fetch_count += 1
                    pending = row[2]
                    if (action == 3 and reads == 3) or (action == 9 and reads == 17):
                        pending = None
                        sticky_memory = True
                elif kind == "register":
                    check(row[2:] == [353 if arch == 2 else 1300, thumb, pc], "PC callback state")
                elif kind == "patch":
                    check(action == 2 and not changed and reads == 1 and row[2:] == [start, 255], "first fetch patch")
                    memory[start], changed = 255, True
                elif kind == "mid-patch":
                    check(action == 11 and not changed and reads == 3 and row[2:] == [start, (start + 3) & MASK], "mid-fetch patch")
                    memory[start] = memory[(start + 3) & MASK] = 255
                    changed = True
                elif kind == "clear":
                    check(action == 8 and not changed and reads == 1 and row[2:] == [start, 32], "callback clear")
                    for offset in range(32):
                        memory.pop((start + offset) & MASK, None)
                    changed = True
                elif kind == "descriptor":
                    check(action == 10 and not changed and row[2:] == [0xa000, 1], "descriptor edit")
                    changed = True
                elif kind == "mode":
                    check(action in (4, 5, 6) and not changed, "single live mode change")
                    pc, thumb, changed = (0x5001 if arch == 2 else 0x5000), False, True
                    check(row[2:] == [thumb, pc], "PC write then explicit Thumb toggle")
                    if action == 6:
                        sticky_register = True
                elif kind == "nested-enter":
                    check(action in (7, 12) and not changed, "one nested call")
                    changed = True
                elif kind == "nested-result":
                    check(type(row[2]) is bool and row[2] == (row[4] == ""), "nested result")
                elif kind == "nested-instruction":
                    check("thumb" not in row[2] and row[2]["address"] == str(0xa000), "defined nested copy")
            flush()
            if result[2]:
                blocks = [row for row in section if row[0] == "block"]
                check(blocks == [["block", step, len(items), "\n".join(item["printed"] for item in items)]], "block display and size")
                for name, index in (("first", 0), ("last", -1)):
                    endpoint = [row for row in section if row[0] == name]
                    expected = ([name, step, True, int(items[index]["address"]), ""] if items else
                                [name, step, False, 0, f"BasicBlock::get{name.title()}Address(): No instruction in the block."])
                    check(endpoint == [expected], "block " + name + " address")
                fetch_cursor = start
                for index, item in enumerate(items):
                    check("thumb" not in item, "never read copied native Thumb")
                    check(len(item["buffer"]) == 16 and item["size"] in (2, 4), "full fetch storage and decoded size")
                    check(int(item["address"]) == (fetch_cursor or int(item["pc"])), "memory cursor versus PC fallback label")
                    check(int(item["next"]) == (int(item["address"]) + item["size"]) & MASK, "wrapped labeled next")
                    check(not item["control"] if index + 1 < len(items) else True, "include first control flow and stop")
                    for field in ("loads", "stores", "reads", "writes", "immediates", "undefined", "expressions"):
                        check(item[field] == [], "fresh instruction effects " + field)
                    if callbacks:
                        check(captured[index] == (fetch_cursor, item["buffer"]), "captured bytes include callback timing")
                    else:
                        check(item["buffer"] == [memory.get((fetch_cursor + offset) & MASK, 0) for offset in range(16)], "suppressed/plain full fetch")
                    fetch_cursor = (fetch_cursor + item["size"]) & MASK
                check(bool(items and items[-1]["control"]) or fetch_cursor not in memory, "only control flow or undefined cursor ends success")
                if callbacks:
                    check(fetch_count == 16 * len(items) and len(captured) == len(items), "terminal instruction still fetches sixteen bytes")
                if request["program"] in (1, 10, 16) and action in (0, 1, 10):
                    check(len(items) == 1 and items[0]["control"], "first control flow terminates despite defined suffix")
                if request["program"] in (12, 13) and action in (0, 1, 10):
                    check(len(items) == 2 and items[-1]["control"], "stop before invalid suffix")
            else:
                check(not [row for row in section if row[0] in ("block", "first", "last", "instruction")], "error returns no partial block")
            probes = [row for row in section if row[0] == "probe"]
            check(len(probes) == 1 and probes[0][2]["address"] == str(0xc000), "same CPU follow-up probe retained")
            check("thumb" not in probes[0][2], "probe uses defined serializer")
        check(rows[cursor] == ["state", step, thumb, pc], "post-call live CPU state")
        cursor += 1
        if arch < 3:
            memory_state(rows[cursor], step)
            cursor += 1
    check(cursor == len(rows), "all ordered rows consumed")
    return checks
