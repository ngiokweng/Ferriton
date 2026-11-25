"""Finite memory-decoder requests and independent fetch/state invariants."""

import itertools
import json

ARCHES = ("arm32", "thumb", "aarch64", "unconfigured")
COUNTS = (0, 1, 2, 5)
ADDRESSES = (0x1000, 0, 2**64 - 2, 0xffffffff, 0x100000000)
MASK = 2**64 - 1
UNCONFIGURED = "Context::checkArchitecture(): You must define an architecture."


def canonical(value):
    """Return compact sorted JSON for a request or observation."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def workloads():
    """Yield all base programs/boundaries and a bounded callback/entry matrix."""
    seen = set()
    products = (
        itertools.product(ARCHES[:3], range(12), range(5), range(4), (0,), (0,)),
        itertools.product(ARCHES[:3], (0, 4, 8, 9), (0, 1), (0, 1, 3), range(1, 12), range(3)),
        itertools.product(ARCHES[:3], (0, 8), (2,), (1, 3), range(1, 12), (0,)),
        itertools.product(("unconfigured",), range(12), range(5), range(4), (0,), (0,)),
    )
    for product in products:
        for values in product:
            if values not in seen:
                seen.add(values)
                yield dict(zip(("arch", "program", "address", "count", "callback", "entry"), values))


def invalid_requests():
    """Yield strict schema, exact-int, bounds, recursive and Unicode traps."""
    base = next(workloads())
    yield from ("", "null", "[]", "true", "0", '"text"', "{", "[" * 1100, "NaN", "Infinity")
    for key in base:
        missing = dict(base)
        del missing[key]
        yield canonical(missing)
        bad = (None, True, False, 0, [], {}, "ARM32", "\u4e2d", "\ud800") if key == "arch" else (
            None, True, False, [], {}, "0", 0.0, -1, 100, 2**64, float("nan"), float("inf"))
        for value in bad:
            yield canonical(base | {key: value})
    yield canonical(base | {"extra": 0})
    yield canonical(base | {"arch": "unconfigured", "entry": 1})
    yield canonical(base | {"arch": "unconfigured", "callback": 1})


def initial_memory(arch, program, start):
    """Derive the fixture's sparse byte map from its explicit program constants."""
    nop = ("00f020e3", "00bf", "1f2003d5")[arch]
    branch = ("000000ea", "00e0", "00000014")[arch]
    ret = ("1eff2fe1", "00bd", "c0035fd6")[arch]
    programs = (nop * 3, branch + nop + ret, "ffffffff", nop + "ffffffff", "",
                nop[:2], nop, nop[:-2],
                ("04001fe500f020e3", "0cbf002001200020", "200040f91f2003d5")[arch],
                ("100a00ee00f020e3", "08bf08bf002000bf", "000080f91f2003d5")[arch],
                ret + nop, nop * 6)
    memory = {(start + i) & MASK: value for i, value in enumerate(bytes.fromhex(programs[program]))}
    if program == 6:
        memory.update({(start + len(bytes.fromhex(nop)) * 2 + i) & MASK: value
                       for i, value in enumerate(bytes.fromhex(nop))})
    return memory


def validate(request, rows):
    """Check fetch ordering, captured bytes, sparse state, guards and callbacks.

    Complete decoded text, IDs, operands, late errors and IT progression are
    unprojected native regression fields, not an independent decoder model.
    """
    arch = ARCHES.index(request["arch"])
    start = ADDRESSES[request["address"]]
    count, action, route = COUNTS[request["count"]], request["callback"], request["entry"]
    memory = initial_memory(arch, request["program"], start) if arch < 3 else {}
    pc, thumb = (0x4000 if arch < 3 else 0), arch == 1
    sticky_memory = sticky_register = changed = False
    reads = cursor = checks = 0

    def check(condition):
        """Count one explicit source-derived assertion and raise with request context."""
        nonlocal checks
        assert condition, (request, "assertion", checks)
        checks += 1

    def state():
        """Check the next physical state and all 32 sparse-memory observations."""
        nonlocal cursor
        check(rows[cursor] == ["state", step, thumb, pc])
        cursor += 1
        if arch < 3:
            check(rows[cursor][:2] == ["memory-state", step])
            actual = rows[cursor][2]
            check(len(actual) == 32)
            for i, item in enumerate(actual):
                at = (start + i) & MASK
                check(item == [at, at in memory, memory.get(at, 0)])
            cursor += 1

    for step in range(2):
        state()
        if route:
            check(rows[cursor] == ["entry", step, "memory" if route == 1 else "register"])
            cursor += 1
        events = []
        while rows[cursor][0] != "result":
            events.append(rows[cursor])
            cursor += 1
        result = rows[cursor]
        cursor += 1
        snapshots = []
        while rows[cursor][0] == "instruction":
            check(rows[cursor][1] == step)
            snapshots.append(rows[cursor][2])
            cursor += 1
        if route:
            check(rows[cursor] == ["exit", step])
            cursor += 1
        fetch_cursor, fetch_index, stride = start, 0, 2 if thumb else 4
        captured = []
        current_buffer = []
        pending = None
        register_visits = 0
        returned_cursors = []
        returned_cursor = start
        for value in snapshots:
            returned_cursors.append(returned_cursor)
            returned_cursor = (returned_cursor + value["size"]) & MASK
        for event in events:
            kind = event[0]
            check(event[1] == step)
            if pending is not None and kind not in ("patch", "mid-patch", "clear", "mode", "descriptor"):
                current_buffer.append(memory.get(pending, 0))
                pending = None
            if kind == "memory":
                check(action != 0 and route != 1 and not sticky_memory)
                if fetch_index and fetch_index % 16 == 0:
                    check(len(current_buffer) == 16)
                    captured.append((fetch_cursor, current_buffer))
                    current_buffer = []
                    if result[2]:
                        stride = snapshots[len(captured) - 1]["size"]
                    elif thumb:
                        # A failed call exposes no vector. Decoder sizes remain regression
                        # data; check only the architecture's finite two/four-byte boundary.
                        delta = (event[2] - fetch_cursor) & MASK
                        check(delta in (2, 4))
                        stride = delta
                    fetch_cursor = (fetch_cursor + stride) & MASK
                at = (fetch_cursor + fetch_index % 16) & MASK
                check(event[2:] == [at, 1, thumb, pc])
                if fetch_index % 16 == 0:
                    check(fetch_cursor in memory)
                reads += 1
                fetch_index += 1
                pending = at
                if fetch_index % 16 == 0:
                    stride = 2 if thumb else 4
            elif kind == "register":
                check(action != 0 and route != 2 and not sticky_register)
                check(fetch_cursor == 0 or (sticky_memory and 0 in returned_cursors))
                check(event[2:] == [353 if arch == 2 else 1300, thumb, pc])
                register_visits += 1
            elif kind == "patch":
                check(action == 2 and not changed and reads == 1)
                check(event[2:] == [start, 255])
                memory[start] = 255
                changed = True
            elif kind == "mid-patch":
                check(action == 11 and not changed and reads == 3)
                check(event[2:] == [start, (start + 3) & MASK])
                memory[start] = memory[(start + 3) & MASK] = 255
                changed = True
            elif kind == "clear":
                check(action == 8 and not changed and reads == 1)
                check(event[2:] == [start, 32])
                for i in range(32):
                    memory.pop((start + i) & MASK, None)
                changed = True
            elif kind == "descriptor":
                check(action == 10 and not changed and reads == 1)
                check(event[2:] == [0xa000, 1])
                changed = True
            elif kind == "mode":
                check(action in (4, 5, 6) and not changed)
                pc, thumb, changed = (0x5001 if arch == 2 else 0x5000), False, True
                check(event[2:] == [thumb, pc])
            elif kind == "nested-enter":
                check(action == 7 and not changed and reads == 1)
                changed = True
            elif kind == "nested-result":
                check(event[2:] == [True, 1, ""])
            elif kind == "nested-instruction":
                value = event[2]
                check(value["address"] == str(0xa000) and value["text"] == "nop")
                check("thumb" not in value)
            elif kind == "nested-exit":
                check(action == 7 and changed)
            else:
                check(False)
        if pending is not None:
            current_buffer.append(memory.get(pending, 0))
        if len(current_buffer) == 16:
            captured.append((fetch_cursor, current_buffer))
        check(result[:2] == ["result", step] and result[3] == len(snapshots))
        if arch == 3:
            check(result == ["result", step, False, 0, UNCONFIGURED] and not events)
        elif count == 0 or start not in initial_memory(arch, request["program"], start):
            check(result == ["result", step, True, 0, ""] and not events)
        elif not result[2]:
            check(not snapshots and bool(result[4]))
            if result[4] in ("fetch-stop", "later-fetch-stop"):
                check(action in (3, 9) and reads == (3 if action == 3 else 17))
                sticky_memory = True
            elif result[4] == "pc-stop":
                check(action == 6 and register_visits == 1)
                sticky_register = True
        else:
            check(result[4] == "" and len(snapshots) <= count)
        at = start
        for index, value in enumerate(snapshots):
            check("thumb" not in value)
            check(value["address"] == str(pc if at == 0 else at))
            check(value["size"] in (2, 4))
            check(value["next"] == str((int(value["address"]) + value["size"]) & MASK))
            check(value["architecture"] == (1 if arch == 2 else 2))
            check(value["cpu_thumb"] == thumb and value["pc"] == str(pc))
            check(value["thread"] == 0 and value["prefix"] == 0)
            check(not value["taken"] and not value["tainted"] and not value["symbolized"])
            for key in ("loads", "stores", "reads", "writes", "immediates", "undefined", "expressions"):
                check(value[key] == [])
            if captured:
                check(value["buffer"] == captured[index][1] and at == captured[index][0])
            else:
                check(value["buffer"] == [memory.get((at + i) & MASK, 0) for i in range(16)])
            at = (at + value["size"]) & MASK
        if result[2] and captured:
            check(len(captured) == len(snapshots))
        if action == 0 and request["program"] in (0, 1, 6, 10, 11) and arch < 3:
            available = {0: 3, 1: 3, 6: 1, 10: 2, 11: 6}[request["program"]]
            check(result[2] and len(snapshots) == min(count, available))
        state()
    check(cursor == len(rows))
    return checks
