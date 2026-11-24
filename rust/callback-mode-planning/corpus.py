"""Derive complete finite mode/dispatch traces independently of the native observer."""

from itertools import product
import json

ARCHES = ("arm32", "aarch64", "unconfigured")
ACTIONS = ("enable", "disable", "clear")
TRIGGERS = ("direct", "memory_read", "register_read", "memory_write", "register_write", "symbolic")


def canonical(value):
    """Return compact stable JSON for a request's frozen identity."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def workloads():
    """Yield every declared flag, clear, ordered callback kind and failure/retry path."""
    for arch, action in product(ARCHES, ACTIONS):
        for mode in ((0,) if action == "clear" else range(12)):
            for mask in (0, 4095, 1 << mode, 4095 ^ (1 << mode)):
                triggers = ("direct", "symbolic") if arch == "unconfigured" else TRIGGERS
                for trigger in triggers:
                    for failure in ((0,) if trigger == "direct" else (0, 1)):
                        yield dict(arch=arch, action=action, mode=mode, mask=mask,
                                   trigger=trigger, failure=failure)


def expected(request):
    """Model flags, shared AST factories, observed state and committed error prefixes."""
    configured = request["arch"] != "unconfigured"
    trigger = request["trigger"]
    counts = [0] * 5
    mask, next_id, array_created = 128, 2, False
    armed, suppressed = True, False
    rows = []

    def snapshot(label):
        rows.append(dict(
            label=label, mask=mask, same_ast=1, held=[1, 7],
            factory=[int(bool(mask & 10)), int(bool(mask & 2)), 7],
            callbacks=counts.copy(), physical=[19, 23, 48] if configured else [],
            seeds=[0, 1] if configured else [], taint=[1, 1] if configured else [],
            next=[next_id, 2] if configured else [],
        ))

    def control():
        nonlocal mask
        snapshot("before-control")
        if request["action"] == "clear":
            mask = 0
        elif request["action"] == "enable":
            mask |= 1 << request["mode"]
        else:
            mask &= ~(1 << request["mode"])
        snapshot("after-control")

    def operate(label):
        nonlocal armed, suppressed, next_id, array_created
        status = "ok"
        if trigger == "direct":
            control()
        elif not suppressed:
            kind = TRIGGERS.index(trigger) - 1
            counts[kind] += 1
            snapshot("first-callback")
            if armed:
                armed = False
                control()
                if request["failure"]:
                    status = "mode callback failure"
                    suppressed = trigger != "symbolic"
            if status == "ok":
                counts[kind] += 1
                snapshot("second-callback")
        if status == "ok" and trigger == "memory_write" and mask & 16:
            # This is the enclosing write's synchronization, after the mode setter.
            # A first array write allocates ARRAY then STORE; later writes only STORE.
            next_id += 1 + int(not array_created)
            array_created = True
        rows.append(dict(label=label, status=status))

    snapshot("default")
    mask = request["mask"]
    snapshot("initial")
    operate("operation")
    snapshot("after-operation")
    operate("retry")
    snapshot("after-retry")
    return rows


def validate(request, actual):
    """Assert every complete row and return the independently checked object-field count."""
    wanted = expected(request)
    if actual != wanted:
        for index, (left, right) in enumerate(zip(actual, wanted)):
            assert left == right, (request, index, left, right)
        raise AssertionError((request, "row count", len(actual), len(wanted)))
    return sum(len(row) for row in wanted)


def invalid_requests():
    """Yield malformed JSON, unknown selectors and strict integer-boundary rejections."""
    base = dict(arch="arm32", action="enable", mode=0, mask=0, trigger="direct", failure=0)
    yield from ("", "{", "null", "[]", '"text"', "false", "0")
    for key in base:
        missing = dict(base)
        del missing[key]
        yield canonical(missing)
        values = (None, True, [], {}, 3.5, "unknown")
        if key in ("mode", "mask", "failure"):
            values += (-1, 2**64, 0.0)
        for value in values:
            yield canonical(base | {key: value})
    yield canonical(base | {"extra": 0})
    yield canonical(base | {"mode": 12})
    yield canonical(base | {"mask": 4096})
    yield canonical(base | {"failure": 2})
    yield canonical(base | {"failure": 1})
    yield canonical(base | {"action": "clear", "mode": 1})
    for trigger in TRIGGERS[1:5]:
        yield canonical(base | {"arch": "unconfigured", "trigger": trigger})
