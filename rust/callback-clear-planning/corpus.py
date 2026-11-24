"""Source-derived finite model for idle clear and post-unwind suppression persistence."""

import itertools
import json

ARCHES = ("arm32", "aarch64", "unconfigured")
KINDS = ("memory_read", "register_read", "memory_write", "register_write", "symbolic")
NULL_ERROR = "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."
OVERLOAD_ERROR = "Callbacks::processCallbacks(): Invalid kind of callback for this C++ polymorphism."
NO_ARCH = "Context::checkArchitecture(): You must define an architecture."


def canonical(request):
    """Encode a request with stable key ordering and no insignificant whitespace."""
    return json.dumps(request, sort_keys=True, separators=(",", ":"))


def workloads():
    """Yield clears outside traversal, including duplicate IDs and all reinstallation masks."""
    for arch, kind, failure, copies, clears, mask in itertools.product(
            ARCHES, KINDS, range(3), (1, 2), (1, 2), range(32)):
        if failure == 2 and kind != "symbolic" or arch == "unconfigured" and kind != "symbolic":
            continue
        yield dict(arch=arch, kind=kind, failure=failure, copies=copies, clears=clears, mask=mask)


def expected(request):
    """Derive every callback event and complete state row without calling the native fixture."""
    configured = request["arch"] != "unconfigured"
    failed_kind = KINDS.index(request["kind"])
    entries = [[3 * kind + slot for slot in range(request["copies"])] for kind in range(5)]
    physical = [19, 23, 48, 0] if configured else []
    suppressed, armed, result = [False] * 4, True, []

    def snapshot(label, status="ok"):
        result.append(dict(label=label, status=status, overload=OVERLOAD_ERROR if any(entries) else "same",
                           same_ast=1, held=7, mask=128, physical=physical.copy(),
                           seeds=[0, 1] if configured else [], taint=[1, 1] if configured else [],
                           next=[2, 2] if configured else [], live=sorted(itertools.chain.from_iterable(entries))))

    def operate(label, kind):
        nonlocal armed
        status = "ok"
        if not configured and kind != 4:
            snapshot(label, NO_ARCH)
            return
        if kind == 4 or not suppressed[kind]:
            for token in entries[kind]:
                if kind < 4:
                    suppressed[kind] = True
                result.append(["visit", token, kind])
                fail = armed and kind == failed_kind
                if fail:
                    armed = False
                if fail and request["failure"]:
                    status = "clear callback failure" if request["failure"] == 1 else NULL_ERROR
                    break
                if kind < 4:
                    suppressed[kind] = False
        if status == "ok":
            if kind == 2:
                physical[3] = 71
            elif kind == 3:
                physical[1] = 71
        snapshot(label, status)

    snapshot("installed")
    operate("before", failed_kind)
    for index in range(request["clears"]):
        entries = [[] for _ in KINDS]
        snapshot("clear" + str(index))
    for kind in range(5):
        operate("empty" + str(kind), kind)
    entries = [[kind * 3 + 2] if request["mask"] & (1 << kind) else [] for kind in range(5)]
    snapshot("reinstalled")
    for kind in range(5):
        operate("after" + str(kind), kind)
    entries = [[] for _ in KINDS]
    snapshot("released")
    return result


def invalid_requests():
    """Yield malformed JSON and strict-schema traps without reaching undefined native inputs."""
    base = next(workloads())
    yield from ("", "{", "null", "[]", "true", "0", '"text"')
    for key in base:
        yield canonical({name: value for name, value in base.items() if name != key})
        for value in (None, [], {}, True, 0.0, "invalid"):
            yield canonical(base | {key: value})
    yield canonical(base | {"extra": 1})
    for key, values in (("failure", (-1, 3, 2)), ("copies", (-1, 0, 3)),
                        ("clears", (-1, 0, 3)), ("mask", (-1, 32, 2**100))):
        for value in values:
            yield canonical(base | {key: value})
    yield canonical(base | {"arch": "unconfigured"})
    for key in ("failure", "copies", "clears", "mask"):
        source = canonical(base)
        for token in ("NaN", "Infinity", "-Infinity", "1e9999", "1e0"):
            yield source.replace(f'"{key}":{base[key]}', f'"{key}":{token}')
