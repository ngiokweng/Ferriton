"""Source-derived finite model for bounded live callback-list appends."""

import itertools
import json

ARCHES = ("arm32", "aarch64", "unconfigured")
KINDS = ("memory_read", "register_read", "memory_write", "register_write", "symbolic")


def canonical(request):
    """Return stable JSON for one future registration bridge input."""
    return json.dumps(request, sort_keys=True, separators=(",", ":"))


def workloads():
    """Yield all bounded combinations, including valid unconfigured registration."""
    for arch, outer, target, flags, chain in itertools.product(ARCHES, KINDS, KINDS, itertools.product((0, 1), (0, 1, 2), (0, 1), (0, 1)), range(3)):
        duplicate, failure, nested, preexisting = flags
        if failure == 2 and outer != "symbolic":
            continue
        if arch == "unconfigured" and (outer != "symbolic" or (nested and target != "symbolic")):
            continue
        yield dict(arch=arch, outer=outer, target=target, duplicate=duplicate,
                   failure=failure, nested=nested, preexisting=preexisting, chain=chain)


def expected(request):
    """Derive every ordered event and complete snapshot from the native contract."""
    outer, target = (KINDS.index(request[key]) for key in ("outer", "target"))
    lists = [[] for _ in KINDS]
    lists[outer] = [0, 1]
    if request["preexisting"] and target != outer:
        lists[target] = [4, 5]
    suppressed = [False] * 4
    armed = True
    chain_left, chain_added = request["chain"], 0
    physical = [19, 23, 48, 0] if request["arch"] != "unconfigured" else []
    rows = []

    def invoke(kind):
        nonlocal armed, chain_left, chain_added
        if kind == 4 or not suppressed[kind]:
            index = 0
            # std::list's stable end includes appends made by an earlier callback.
            while index < len(lists[kind]):
                token = lists[kind][index]
                if kind < 4:
                    suppressed[kind] = True
                rows.append(["visit", token, kind])
                if (token == 2 or token >= 6) and chain_left:
                    chain_left -= 1
                    added = 6 + chain_added
                    chain_added += 1
                    lists[target].append(added)
                    rows.append(["append", added, target])
                if token == 0 and armed:
                    armed = False
                    for added in range(2, 4 if request["duplicate"] else 3):
                        lists[target].append(added)
                        rows.append(["append", added, target])
                    if request["nested"]:
                        invoke(target)
                        rows.append(["nested-ok", 0, target])
                    if request["failure"]:
                        message = ("registration callback failure" if request["failure"] == 1 else
                                   "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node.")
                        raise RuntimeError(message)
                if kind < 4:
                    suppressed[kind] = False
                index += 1
        if kind == 2:
            physical[3] = 71
        if kind == 3:
            physical[1] = 71

    for label, kind in (("first", outer), ("retry", outer), ("target", target), ("target-retry", target)):
        status = "ok"
        # Unconfigured concrete target probes fail before callback dispatch.
        if not physical and kind != 4:
            status = "Context::checkArchitecture(): You must define an architecture."
        else:
            try:
                invoke(kind)
            except RuntimeError as error:
                status = str(error)
        rows.append(dict(label=label, status=status, same_ast=1, held=7, mask=128,
                         physical=physical.copy(), seeds=[0, 1] if physical else [],
                         taint=[1, 1] if physical else [], next=[2, 2] if physical else []))
    return rows


def validate(request, actual):
    """Check every native row against the independent model, returning checked field count."""
    wanted = expected(request)
    assert actual == wanted, (request, actual, wanted)
    return sum(len(row) for row in wanted)


def invalid_requests():
    """Yield malformed shapes, exact-type traps, selectors and unsupported entry combinations."""
    yield from ("", "{", "null", "[]", "true", "0", '"text"')
    base = next(workloads())
    for key in base:
        yield canonical({name: value for name, value in base.items() if name != key})
    yield canonical(base | {"extra": 0})
    for key in ("arch", "outer", "target"):
        for value in (None, 0, True, [], {}, "unknown", "SYMBOLIC", "symbolic\u0000", "符號🙂"):
            yield canonical(base | {key: value})
    for key in ("duplicate", "failure", "nested", "preexisting", "chain"):
        for value in (None, True, False, -1, 3, 0.0, 1.0, "0", [], {}):
            yield canonical(base | {key: value})
    yield canonical(base | {"failure": 2})
    yield canonical(base | {"arch": "unconfigured"})
    yield canonical(base | {"arch": "unconfigured", "outer": "symbolic", "nested": 1})


def lea_workloads():
    """Yield actual operand edits and both failure stages on both ARM targets."""
    for arch, failure in itertools.product(ARCHES[:2], range(3)):
        yield dict(arch=arch, failure=failure)


def lea_expected(request):
    """Derive live operand, LEA refresh, sticky suppression and retained-node rows."""
    stage = request["failure"]
    rows = [["initial", 264, 264, 8, 256]]
    if stage == 0:
        rows += [["tail", 528, 528, 16, 512], ["added", 528, 528, 16, 512],
                 ["read", "77"], ["after", 792, 792, 24, 768],
                 ["initial", 792, 792, 24, 768], ["tail", 792, 792, 24, 768],
                 ["added", 792, 792, 24, 768], ["retry", "77"],
                 ["after", 792, 792, 24, 768], ["held", 264, 0]]
    else:
        if stage == 2:
            rows.append(["refresh", 264, 264, 16, 512])
        message = "appending memory callback failure" if stage == 1 else "appending LEA refresh failure"
        rows += [["read", message], ["after", 264, 264, 16, 512],
                 ["retry", "9"], ["after", 264, 264, 16, 512], ["held", 264, 1]]
    return rows


def lea_invalid_requests():
    """Yield malformed LEA witness requests without accepting booleans as integers."""
    yield from ("", "{", "null", "[]", "true", "0", '"text"')
    base = next(lea_workloads())
    yield canonical({"arch": "arm32"})
    yield canonical({"failure": 0})
    yield canonical(base | {"extra": 0})
    for value in (None, 0, True, [], {}, "unconfigured", "符號🙂"):
        yield canonical(base | {"arch": value})
    for value in (None, True, False, -1, 3, 0.0, 1.0, "0", [], {}):
        yield canonical(base | {"failure": value})
