"""Independent finite model for defined live callback erasure and idle clearing."""

import itertools
import json

ARCHES = ("arm32", "aarch64", "unconfigured")
KINDS = ("memory_read", "register_read", "memory_write", "register_write", "symbolic")
POSITIONS = ("before", "after", "duplicate", "missing", "same_id")
NULL_ERROR = "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."
NO_ARCH = "Context::checkArchitecture(): You must define an architecture."


def canonical(request):
    """Encode one future bridge input with stable key order and LF-safe strings."""
    return json.dumps(request, sort_keys=True, separators=(",", ":"))


def workloads():
    """Yield finite guarded erasures which never invalidate an active native entry."""
    for arch, outer, target, position, nested, failure, append in itertools.product(
            ARCHES, KINDS, KINDS, POSITIONS, range(3), range(3), range(2)):
        if nested == 2 and outer == target:
            continue
        if failure == 2 and (target if nested == 2 else outer) != "symbolic":
            continue
        if arch == "unconfigured" and (outer != "symbolic" or nested == 2):
            continue
        for caught in range(2) if position == "missing" else (0,):
            yield dict(arch=arch, outer=outer, target=target, position=position,
                       nested=nested, failure=failure, append=append, caught=caught)


def expected(request):
    """Derive all ordered events, callable-lifetime probes and complete state rows."""
    outer, target = (KINDS.index(request[key]) for key in ("outer", "target"))
    lists = [[] for _ in KINDS]
    lists[outer] = [0, 1, 2, 3]
    if target != outer:
        lists[target] = [4, 5, 6, 8]
    suppressed = [False] * 4
    armed, entered = True, False
    physical = [19, 23, 48, 0] if request["arch"] != "unconfigured" else []
    rows = []

    def invoke(kind):
        nonlocal armed, entered
        if not physical and kind != 4:
            raise RuntimeError(NO_ARCH)
        if kind == 4 or not suppressed[kind]:
            # Registration tokens model stable list nodes, independently of Vec indexes.
            cursor = lists[kind][0] if lists[kind] else None
            while cursor is not None:
                token = cursor
                if kind < 4:
                    suppressed[kind] = True
                rows.append(["visit", token, kind])
                if request["nested"] == 2 and token == 1 and not entered:
                    entered = True
                    invoke(target)
                    rows.append(["nested-ok", token, target])
                if token == (5 if request["nested"] == 2 else 1) and armed:
                    armed = False
                    victim_kind = outer if request["nested"] == 2 else target
                    base = 0 if victim_kind == outer else 4
                    position = request["position"]
                    victim = 10 if position == "missing" else base + (2 if position in ("after", "duplicate") else 0)
                    if position == "missing":
                        if not request["caught"]:
                            raise RuntimeError("Unable to find callback for removal")
                        rows.append(["missing", victim, victim_kind])
                    else:
                        lists[victim_kind].remove(victim)
                        rows.extend((["remove", victim, victim_kind], ["expired", victim, 1]))
                    if request["append"]:
                        lists[victim_kind].append(7)
                        rows.append(["append", 7, victim_kind])
                    if request["nested"] == 1:
                        invoke(target)
                        rows.append(["nested-ok", token, target])
                    if request["failure"]:
                        raise RuntimeError("removal callback failure" if request["failure"] == 1 else NULL_ERROR)
                if kind < 4:
                    suppressed[kind] = False
                # Every witness retains its active token, even across nested erasure.
                following = lists[kind][lists[kind].index(token) + 1:]
                cursor = following[0] if following else None
        if kind == 2:
            physical[3] = 71
        elif kind == 3:
            physical[1] = 71

    for label, kind in (("first", outer), ("retry", outer), ("target", target),
                        ("target-retry", target), ("cleared", outer), ("readded", outer)):
        if label == "cleared":
            for entries in lists:
                entries.clear()
        elif label == "readded":
            lists[outer].append(9)
        status = "ok"
        try:
            invoke(kind)
        except RuntimeError as error:
            status = str(error)
        rows.append(dict(label=label, status=status, same_ast=1, held=7, mask=128,
                         physical=physical.copy(), seeds=[0, 1] if physical else [],
                         taint=[1, 1] if physical else [], next=[2, 2] if physical else [],
                         live=sorted(token for entries in lists for token in entries)))
    return rows


def lea_workloads():
    """Yield actual memory/LEA mutations with prior/next erasure and failure retry."""
    for arch, position, refresh, failure, append in itertools.product(
            ARCHES[:2], POSITIONS[:2], range(2), range(3), range(2)):
        yield dict(arch=arch, position=position, refresh=refresh, failure=failure, append=append)


def lea_expected(request):
    """Derive every live-operand row from callback/refresh ordering and sticky failures."""
    rows, entries = [], [0, 1, 2]
    address, lea, displacement, base = 264, 264, 8, 256
    armed, ready, suppressed = True, False, False

    def state(label):
        rows.append([label, address, lea, displacement, base])

    def erase():
        entries.remove(0 if request["position"] == "before" else 2)
        state("removed")
        if request["append"]:
            entries.append(3)

    for label in ("read", "retry"):
        status = None
        if not suppressed:
            cursor = entries[0]
            while cursor is not None:
                token = cursor
                suppressed = True
                state(("before", "actor", "after", "appended")[token])
                if token == 1 and armed:
                    armed, ready = False, True
                    displacement, base = 16, 512
                    if not request["refresh"]:
                        erase()
                    if request["failure"] == 1:
                        status = "removing memory callback failure"
                        break
                if ready:
                    ready = False
                    state("refresh")
                    if request["refresh"]:
                        erase()
                    if request["failure"] == 2:
                        status = "removing LEA refresh failure"
                        break
                address = lea = base + displacement
                suppressed = False
                following = entries[entries.index(token) + 1:]
                cursor = following[0] if following else None
        state(label)
        # Callback zero always successfully refreshed first, replacing the held root.
        rows.append([status if status else "77" if address == 528 else "9", 0, 264])
    return rows


def malformed(base, selector_tables, integer_ranges):
    """Yield malformed shapes, decoded-key errors and exact integer-type traps."""
    yield from ("", "{", "null", "[]", "true", "0", '"text"')
    for key in base:
        yield canonical({name: value for name, value in base.items() if name != key})
    yield canonical(base | {"extra": 0})
    for key, table in selector_tables.items():
        for value in (None, 0, True, [], {}, "unknown", "符號🙂"):
            yield canonical(base | {key: value})
        assert base[key] in table
    for key, maximum in integer_ranges.items():
        for value in (None, True, False, -1, maximum + 1, 0.0, 1.0, "0", [], {}):
            yield canonical(base | {key: value})


def invalid_requests():
    """Reject malformed scenarios and combinations outside the guarded native domain."""
    base = next(workloads())
    yield from malformed(base, dict(arch=ARCHES, outer=KINDS, target=KINDS, position=POSITIONS),
                         dict(nested=2, failure=2, append=1, caught=1))
    yield canonical(base | dict(nested=2))
    yield canonical(base | dict(failure=2))
    yield canonical(base | dict(arch="unconfigured"))
    yield canonical(base | dict(arch="unconfigured", outer="symbolic", nested=2))


def lea_invalid_requests():
    """Reject malformed memory/LEA scenarios and undeclared selectors."""
    base = next(lea_workloads())
    yield from malformed(base, dict(arch=ARCHES[:2], position=POSITIONS[:2]),
                         dict(refresh=1, failure=2, append=1))
    yield canonical(base | dict(arch="unconfigured"))
    yield canonical(base | dict(position="duplicate"))
