"""Generate finite IR/NOP scenarios and assert source-derived state invariants."""

import itertools
import json

ARCHES = ("arm32", "thumb", "aarch64", "unconfigured")
FIELDS = ("entry", "modes", "seed", "address", "callback", "shape")
LIMITS = (3, 8, 8, 5, 8, 8)
UNCONFIGURED = "Context::checkArchitecture(): You must define an architecture."
NO_IR = "Context::checkIrBuilder(): IR builder is undefined, you should define an architecture first."


def canonical(value):
    """Return compact JSON with a stable key order for one request."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def workloads():
    """Yield every mode/seed pair plus selected boundaries, callback failures and LEAs."""
    values = set(itertools.product(ARCHES, range(3), range(8), range(8), (0,), (0,), (0,)))
    values.update(itertools.product(ARCHES[:3], range(3), range(4), (0, 7), range(1, 5), (0,), (0,)))
    values.update(itertools.product(ARCHES[:3], range(3), range(4), (0, 4), (0, 3), range(1, 8), (0,)))
    values.update(itertools.product(ARCHES[:3], (1, 2), range(4), (0, 7), (0, 4), (0,), range(2, 7)))
    values.update(itertools.product(ARCHES[:3], (1, 2), (0, 1, 3), (7,), (0,), (2, 4, 5), (2, 3)))
    values.update(itertools.product(ARCHES, (0,), (0, 3), (0, 7), (0, 3), (0, 2), (1, 7)))
    for row in sorted(values):
        yield dict(zip(("arch", *FIELDS), row))


def invalid_requests():
    """Yield malformed JSON and strict-type, missing-key and fixture-domain traps."""
    yield from ("", "null", "[]", "true", "1", '"text"', "{", "NaN", "Infinity", "[" * 1100)
    base = dict(arch="arm32", entry=0, modes=0, seed=0, address=0, callback=0, shape=0)
    for key in base:
        yield canonical({name: value for name, value in base.items() if name != key})
        for value in (None, True, False, "0", [], {}, -1, 0.0, 999999999999999999999):
            yield canonical(base | {key: value})
    for key, value in (("arch", "ARM32"), ("arch", "\ud800"), ("entry", 3), ("modes", 8),
                       ("seed", 8), ("address", 5), ("callback", 8), ("shape", 8), ("extra", 0)):
        yield canonical(base | {key: value})
    yield canonical(base | {"shape": 2})
    yield canonical(base | {"entry": 1, "shape": 1})


def validate(request, rows):
    """Check guards, true NOP arithmetic/taint/mode cleanup and complete per-call structure.

    Decoder fields, callback-error partial states and graph serialization remain
    regression observations; their native composition comparison is separate.
    """
    checks = 0

    def check(condition, label):
        nonlocal checks
        assert condition, (request, label)
        checks += 1

    check(isinstance(rows, list), "observer returned ordered rows")
    for step in range(2):
        section = [row for row in rows if row[1] == step]
        before = [row[2] for row in section if row[0] == "before"]
        after = [row[2] for row in section if row[0] == "after"]
        status = [row for row in section if row[0] == "status"]
        eb = [row for row in section if row[0] == "engine-before"]
        ea = [row for row in section if row[0] == "engine-after"]
        check(len(before) == len(after) == len(status) == len(eb) == len(ea) == 1, "one complete attempt")
        before, after, status, eb, ea = before[0], after[0], status[0], eb[0], ea[0]
        check(section.index(eb) < section.index(status) < section.index(ea), "observable call order")
        for state in (before, after):
            check(int(state["next"]) == (int(state["address"]) + state["size"]) % 2**64, "wrapping next label")
            check(len(state["buffer"]) == 16, "complete initialized buffer")
        check(all(row[3] == 0 for row in section if row[0] == "registry-count"), "NOP never pushes paths")
        if request["arch"] == "unconfigured":
            wanted = UNCONFIGURED if request["entry"] == 0 else NO_IR
            check(status == ["status", step, False, -1, wanted], "distinct entry guards")
            check(before == after and eb[2:] == ea[2:], "unconfigured retains all state")
            continue
        check(bool(status[2]) == (status[4] == ""), "exception versus fault result")
        if not status[2]:
            continue
        unknown = request["entry"] == 2
        check(status[3] == (3 if unknown else 0), "native fault domain")
        for name in ("loads", "stores", "reads", "immediates"):
            check(not after[name], "pre-IR clears old " + name)
        for name in ("thread", "prefix", "taken", "undefined"):
            check(after[name] == before[name], "preserve non-cleared " + name)
        check(after["tainted"] == before["tainted"], "sticky old taint with untainted NOP results")
        check(not after["expressions"] or all(not expr[0] for expr in after["expressions"]), "old expression detached")
        if unknown:
            check(not after["expressions"] and not after["writes"], "unknown fault still postprocesses")
            if request["callback"] == 0:
                check(eb[2:] == ea[2:], "unknown without hooks does not execute or untaint PC")
            continue
        check(not ea[4], "NOP clears physical PC taint")
        if request["callback"] != 0:
            continue
        width = 64 if request["arch"] == "aarch64" else 32
        value = (int(after["address"]) + after["size"]) % 2**width
        check(ea[2] == (value if width == 64 else value & ~1), "physical PC arithmetic")
        check(ea[3] == (eb[3] or bool(value & 1) if width == 32 else False), "ARM odd PC mode switch")
        cleanup = bool(request["modes"] & 1 or request["modes"] & 2 and not before["tainted"])
        check(len(after["expressions"]) == (0 if cleanup else 1), "mode expression cleanup")
        check(len(after["writes"]) == (0 if cleanup else 1), "mode write cleanup")
        pcrows = [row for row in section if row[0] == "pc-symbolic"]
        check(pcrows[-1][2] == (not cleanup), "cleanup concretizes PC owner")
        if not cleanup:
            check(int(after["expressions"][0][6]) == value, "symbolic PC retains masked odd value")
            check(after["expressions"][0][4] == "Program Counter", "exact expression comment")
    return checks
