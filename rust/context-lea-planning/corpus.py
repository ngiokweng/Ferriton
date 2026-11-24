"""Independent expectations for the bounded Context LEA native contract."""

from itertools import product
import json


def workloads():
    """Yield every supported native scenario across both ARM architectures."""
    shapes = {
        "init": (range(4), range(3), range(4)),
        "refresh": (range(3), range(2), range(4)),
        "failure": (range(2), range(2), range(2)),
        "symbolic": (range(2), range(2), range(2)),
        "boundary": (range(4), range(2), (0,)),
        "read-order": (range(3), range(2), range(2)),
    }
    for arch in ("arm32", "aarch64"):
        for family, dimensions in shapes.items():
            for a, b, c in product(*dimensions):
                yield dict(arch=arch, family=family, a=a, b=b, c=c)


def expected(req):
    """Compute ordered rows from the documented contract, without an oracle call."""
    family, a, b, c = (req[key] for key in ("family", "a", "b", "c"))
    width = 32 if req["arch"] == "arm32" else 64
    base, index = ("r0", "r1") if width == 32 else ("x0", "x1")

    def state(label, address, value, bits=width, symbolic=False):
        return [label, address, value, bits, symbolic]

    if family == "init":
        address = (0, 8192, 2**64 - 1)[b]
        sign = -1 if c & 1 else 1
        first = (1024 if c & 2 else 256) + sign * 12 + 8
        second = (1024 if c & 2 else 512) + sign * 20 + 8
        forced = a != 2
        initial_address = first if address == 0 or forced else address
        final_address = second if forced else initial_address
        return [state("initial", initial_address, first),
                state("second", final_address, second), ["retained", first, True]]
    if family == "refresh":
        address = 0 if c & 2 else 8192
        value, bits = (276, width) if b else (0, 0)
        if b:
            address = 276
        rows = []
        for hook in range(a if c & 1 else 0):
            rows.append(state(f"hook{hook}", address, value, bits))
            if b:
                rows += [["register", base, 512 + hook * 256],
                         ["register", index, 5 + hook]]
                value = 540 + hook * 260
                address = value
        result = (170 if a == 1 else 187) if a and b and c & 1 else 90
        return rows + [["read", result], state("after", address, value, bits),
                       ["retained", 276 if b else 0, bool(a and b and c & 1)]]
    if family == "failure":
        rows = [state("hook0", 276, 276)]
        if a:
            rows.append(["register", base, 512])
        message = "lea register failure" if a else "lea memory failure"
        rows += [["read", message], state("after", 276, 276)]
        if c:
            rows.append(["retry", 90])
            if not a:
                rows.append(["register", base, 512])
            rows.append(["register-retry", 512])
        return rows + [["retained", 276, False]]
    if family == "symbolic":
        address = 276
        retained = 276 if a else 532
        return [state("initial", address, 276, symbolic=True),
                state("live", address, retained, symbolic=True),
                state("rebuilt", 532 if b else address, 532, symbolic=not a),
                ["retained", retained, True, True]]
    if family == "read-order":
        rows = []
        index_value = 7 if not b and a != 1 else 3
        if not b:
            rows.append(["register", base, 256])
        rows.append(["register", index, index_value])
        value = (1024 if b else 256) + 4 * index_value + 8
        symbolic = bool(c and not b)
        physical_base = 512 if a != 0 else 256
        return rows + [state("after", value, value, symbolic=symbolic),
                       ["physical", physical_base, index_value, bool(c and a == 0)]]
    if a == 0:
        return [["unconfigured", "Context::checkSymbolic(): Symbolic engine is undefined, "
                 "you should define an architecture first."], state("after", 8192, 0, 0)]
    if a == 1:
        return [state("zero-width", 0, 7, 8), ["same", True]]
    if a == 2:
        return [state("base-width", 276, 276)]
    return [state("displacement-width", 255, 255, 8)]


def invalid_requests():
    """Yield malformed transport and domain inputs, including bool/float integers."""
    yield from ("", "null", "[]", "{}", "false", "\"text\"", "{", "NaN")
    valid = dict(arch="arm32", family="init", a=0, b=0, c=0)
    for key, values in {
        "arch": (None, "x86", 0, []),
        "family": (None, "unknown", 0, {}),
        "a": (-1, 4, True, 0.0, "0", None, 2**64),
        "b": (-1, 3, False, 0.0),
        "c": (-1, 4, True, 0.0),
    }.items():
        for value in values:
            yield json.dumps(valid | {key: value})
    yield json.dumps(valid | {"extra": 0})
    yield json.dumps({key: value for key, value in valid.items() if key != "c"})
