"""Derive complete finite traces from native ownership, counter and dispatch rules."""

from copy import deepcopy
from itertools import product
import json

ARCHES = ("arm32", "aarch64")
OPERATIONS = ("register", "registers", "memory")
TARGETS = ("parent", "alias", "other", "flag", "invalid", "foreign", "vector", "zero")
STORAGE = ("bitvector", "aligned", "array", "array_aligned")
RETENTION = ("none", "handles", "references")
TRIGGERS = ("direct", "register_read", "memory_read", "register_write", "symbolic")
# Public ARM enum IDs are retained ADR-010 metadata, not inferred from this observer.
REGISTERS = {"arm32": (1285, 1286, 1302), "aarch64": (288, 289, 356, 360)}
NO_SYMBOLIC = "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first."


def canonical(value):
    """Return stable compact JSON for requests and frozen input identity."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def workloads():
    """Yield direct/scoped ownership clears, failure retries and unconfigured calls."""
    for arch, operation, storage, retention, trigger in product(ARCHES, OPERATIONS, STORAGE, RETENTION, TRIGGERS):
        targets = TARGETS if operation == "register" else ("parent",)
        for target, failure in product(targets, (0,) if trigger == "direct" else (0, 1)):
            yield dict(arch=arch, operation=operation, target=target, storage=storage,
                       retention=retention, trigger=trigger, failure=failure)
    for operation in OPERATIONS:
        yield dict(arch="unconfigured", operation=operation, target="parent", storage="bitvector",
                   retention="none", trigger="direct", failure=0)


def expected(request):
    """Return the entire source-derived trace, including all weak-membership rows."""
    if request["arch"] == "unconfigured":
        return [{"label": "error", "message": NO_SYMBOLIC}]
    arch, operation, target, storage, retention, trigger, failure = (
        request[key] for key in ("arch", "operation", "target", "storage", "retention", "trigger", "failure"))
    ids = REGISTERS[arch]
    count = len(ids)
    parent = {"parent": ids[0], "alias": ids[0], "other": ids[1], "flag": ids[2],
              "invalid": 0, "foreign": REGISTERS["aarch64" if arch == "arm32" else "arm32"][0],
              "vector": ids[3] if arch == "aarch64" else ids[1],
              "zero": 354 if arch == "aarch64" else ids[0]}[target]
    aligned = storage in ("aligned", "array_aligned")
    array = storage in ("array", "array_aligned")
    end = count + 4 + int(aligned or array)
    byte_base = count + int(aligned or array)
    registers = dict(zip(ids, range(count)))
    memory = True
    retained = retention != "none"
    physical = [19, 23, 1, 48, 49, 50, 51]
    callbacks = [0] * 5
    next_id = end
    suppression = False
    rows = [{"label": "target", "parent": parent, "valid": int(target not in ("invalid", "foreign"))}]

    def snapshot(label, sentinel=None):
        # These independent seed graphs share no register references with memory.
        # Each retained expression/reference keeps its seed subgraph alive.
        live = set(registers.values())
        if memory:
            live.update(range(count, end))
        if retained:
            live.update(range(end))
        variables = sorted(value for value in live if value < count)
        if any(value >= count for value in live):
            variables.append(count)
        if sentinel is not None:
            live.add(sentinel)
        rows.append(dict(label=label, physical=physical.copy(), registers=sorted(map(list, registers.items())),
                         bytes=[[4096 + offset, byte_base + 3 - offset] for offset in range(4)] if memory else [],
                         expressions=sorted(live), variables=variables, next=[next_id, count + 1],
                         array=count + 4 if memory and array else -1,
                         aligned=[[4096, 4, count]] if memory and aligned and not array else [],
                         callbacks=callbacks.copy(), taint=[1, 0, 1], modes=[int(aligned), int(array)]))

    def control():
        nonlocal memory
        snapshot("before-control")
        if operation == "register":
            registers.pop(parent, None)
        elif operation == "registers":
            registers.clear()
        else:
            memory = False
        snapshot("after-control")

    def invoke():
        nonlocal next_id, suppression
        if trigger == "direct":
            control()
            return
        kind = {"register_read": 0, "memory_read": 1, "register_write": 2, "symbolic": 4}[trigger]
        reserved = next_id
        if kind == 4:
            next_id += 1
        if kind == 4 or not suppression:
            if kind != 4:
                suppression = True
            callbacks[kind] += 1
            snapshot("callback")
            control()
            if failure:
                rows.append({"label": "error", "message": "controls callback failure"})
                return
            suppression = False
        if kind == 2:
            physical[1] = 7
            registers.pop(ids[1], None)
        if kind == 4:
            rows.append({"label": "allocated", "id": reserved})

    snapshot("initial")
    invoke()
    snapshot("after")
    if failure:
        invoke()
        snapshot("retry")
    elif trigger == "direct":
        control()
        snapshot("repeat")
    retained = False
    snapshot("released")
    sentinel = next_id
    next_id += 1
    callbacks[4] += 1
    snapshot("callback")
    rows.append({"label": "sentinel", "id": sentinel})
    snapshot("final", sentinel=sentinel)
    return rows


def validate(request, actual):
    """Require every complete row to equal the finite model and return checked-field counts."""
    wanted = expected(request)
    assert len(actual) == len(wanted), (request, "row count", len(actual), len(wanted))
    for index, (observed, derived) in enumerate(zip(actual, wanted)):
        assert observed == derived, (request, index, observed, derived)
    return sum(len(row) for row in wanted)


def invalid_requests():
    """Yield malformed transport, selector, combination and integer-token cases."""
    base = next(workloads())
    yield from ("", "{", "null", "[]", "true", "1", '"text"')
    for key in base:
        missing = deepcopy(base)
        del missing[key]
        yield canonical(missing)
        for value in (None, [], {}, True, "unsupported", -1, 0.0):
            yield canonical(base | {key: value})
    yield canonical(base | {"extra": 0})
    yield canonical(base | {"failure": 1})
    yield canonical(base | {"operation": "memory", "target": "alias"})
    yield canonical(base | {"arch": "unconfigured", "storage": "array"})
    yield canonical(base).replace('"failure":0', '"failure":0e0')
    yield canonical(base).replace('"failure":0', '"failure":1e9999')
    yield canonical(base).replace('"arch":"arm32"', '"arch":"arm３２"')
