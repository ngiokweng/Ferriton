"""Independent expectations for mixed memory, preserved effects and refresh failures."""

from itertools import product
import json

from corpus import OLD, NEW

FAMILIES = ("mixed-refresh", "prepopulated", "foreign-implicit", "refresh-failure")
SHAPES = ((3, 2, 2), (7, 2, 2), (4, 1, 2), (2, 2, 2))


def workloads():
    """Yield supplemental witnesses without changing the initial frozen corpus."""
    for arch, (family, shape) in product(("arm32", "aarch64"), zip(FAMILIES, SHAPES)):
        for a, b, c in product(*(range(n) for n in shape)):
            yield dict(arch=arch, family=family, a=a, b=b, c=c)


def expected(req):
    """Compute memory bytes, effect counts, handle membership and callback order independently."""
    arch, family, a, b, c = (req[k] for k in ("arch", "family", "a", "b", "c"))
    arm = arch == "arm32"
    width, base, index = (32, "r0", "r1") if arm else (64, "x0", "x1")

    def read(name, value):
        return ["read", name, 0, 0, value, width, False]

    if family == "mixed-refresh":
        mask = (2, 5, 15)[a]
        # Updating the new location's variable also synchronizes its physical bytes.
        concrete = 0xaabbccdd
        value = sum(((OLD if mask & (1 << i) else concrete) >> (i * 8) & 255) << (i * 8) for i in range(4))
        retained = sum((0x99 if mask & (1 << i) else concrete >> (i * 8) & 255) << (i * 8) for i in range(4))
        return [["mem-hook", 0x100, 4], ["reg-hook", base], ["reg-hook", index], ["reg-hook", base], ["reg-hook", index],
                ["result", value, 32, True], ["operand", 0x200, 4, True], ["state", 1, 2, 0, 0, 0, 0],
                ["load", 0x200, 4, True, value, 32, True], read(base, 0x1fc), read(index, 4),
                ["retained-first", retained, 32, True]]
    if family == "foreign-implicit":
        names = ([base] if a not in (1, 3) else []) + ([index] if a not in (2, 3) else [])
        return ([["reg-hook", name] for name in names] + [["result", OLD, 32, False], ["state", 1, len(names), 0, 0, 0, 0],
                ["load", 0x100, 4, False, OLD, 32, False]] + [read(name, 0x100 if name == base else 4) for name in names])
    if family == "refresh-failure":
        return ([["mem-hook", 0x100, 4], ["reg-hook", base]] + ([["reg-hook", index]] if a else []) +
                [["result", "refresh hook failure"], ["operand", 0x100, 4, True], ["lea", 0x100],
                 ["state", 0, 0, 0, 0, 0, 0], ["probe-memory", OLD], ["probe-register", base, 0x1fc]])
    if family == "prepopulated":
        rows = []
        if a == 2:
            rows += [["reg-hook", base], ["reg-hook", index], ["first", "register hook failure"]]
        elif a == 3:
            rows += [["first", "SymbolicEngine::getShiftAst(): ID_SHIFT_RRX_REG is an invalid shift operand."]]
        else:
            value, bits, symbolic = ((5, 32, False) if a == 1 else (3, 32, False) if a == 6 else
                                     (OLD, 32, bool(b)) if a == 5 else (0x100, width, bool(b)))
            rows.append(["first", value, bits, symbolic])
        if a in (4, 5, 6):
            value, bits, symbolic = ((0x201, width, False) if a == 4 else (12, 32, False) if a == 6 else (OLD, 32, bool(b)))
            rows.append(["second", value, bits, symbolic])
        if a not in (2, 3):
            rows.append(["membership", "first", True])
        if a in (4, 5, 6):
            rows += [["membership", "second", True], ["same-node", a == 5 and bool(b)]]
        if a == 2:
            rows.append(["published-load", OLD, 32, False])
        loads = 2 if a == 2 or (a == 5 and b) else 3 if a == 5 else 1
        reads = 2 if a in (0, 2) else 3 if a == 4 else 1
        immediates = 2 if a == 1 else 3 if a == 6 else 1
        rows += [["state", loads, reads, immediates, 1, 1, 1], ["seed-handles", True, True, True, True, True, True],
                 ["sentinels", 0x3000, 17, True, True, True, 1, 1]]
        return rows
    raise AssertionError(family)


def invalid_requests():
    """Exercise new dimension boundaries and strict scalar token kinds."""
    for family, shape in zip(FAMILIES, SHAPES):
        for key, limit in zip(("a", "b", "c"), shape):
            for bad in (-1, limit, None, False, 0.0):
                yield json.dumps(dict(arch="arm32", family=family, a=0, b=0, c=0) | {key: bad})
