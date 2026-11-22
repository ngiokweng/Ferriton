"""Inputs and independent expectations for the direct Context contract."""

from itertools import product

from context_callback import ARCHES, SIZES

MR, RR, MW, RW = range(4)
BASE = 0x1000
MAX_ADDRESS = (1 << 64) - 1
BYTES = [0x12, 0x34, 0x56]
MISSING_ARCH = "Context::checkArchitecture(): You must define an architecture."


def workloads():
    parameters = {
        "ordering": product(range(4), range(2), (0,)),
        "reentry": ((a, b, c) for a, b, c in product(range(4), range(4), range(2))
                    if a != b or c == 0),
        "error": product(range(4), range(4), (0,)),
        "memory": product(SIZES, range(2), range(2)),
        "register": product(range(2), (0,), (0,)),
        "lifecycle": product(range(5), (0,), (0,)),
        "area-error": product(range(3), range(2), (0,)),
        "memory-sync": ((a, b, c) for a, b, c in product(range(3), range(2), range(2))
                        if a == 2 or c == 0),
    }
    for family, variants in parameters.items():
        for (a, b, c), arch in product(variants, ARCHES):
            yield dict(arch=arch, family=family, a=a, b=b, c=c)


def invalid_requests(compact):
    valid = dict(arch="arm32", family="ordering", a=0, b=0, c=0)
    yield from ("", "null", "[]", "0", "{", "{\"x\":2}", "[[" * 1500)
    yield compact({key: value for key, value in valid.items() if key != "arch"})
    yield compact({**valid, "extra": None})
    for key, values in {
        "arch": ("x86", None, []),
        "family": ("unknown", {}, 0),
        "a": (-1, 4, 2**32, True, 0.0, "0", None),
        "b": (-1, 2, False, 0.0),
        "c": (1, False, None),
    }.items():
        for value in values:
            yield compact({**valid, key: value})
    yield compact({**valid, "family": "reentry", "c": 1})
    yield compact({**valid, "family": "memory", "a": 6})
    yield compact({**valid, "family": "memory-sync", "c": 1})


def expected(req):
    arch, family, a, b, c = (req[key] for key in ("arch", "family", "a", "b", "c"))
    arm32 = arch == "arm32"
    cpu = "Arm32Cpu" if arm32 else "AArch64Cpu"
    names = ("r0", "r1") if arm32 else ("w0", "x1")

    def event(label, kind, offset=0):
        value = 19 + offset if kind in (MW, RW) else 0
        if kind in (MR, MW):
            return [label, kind, BASE + offset, 1, value]
        return [label, kind, names[offset], value]

    if family == "ordering":
        duplicate = [event("duplicate", a)] if b else []
        return [["disabled", 0], event("a", a), *duplicate, event("b", a), ["first", 0],
                *duplicate, event("b", a), ["removed", 0],
                ["missing", "Unable to find callback for removal"], ["cleared", 0]]

    if family == "reentry":
        memory, regs = [0, 7], [0, 11]

        def apply(kind, slot):
            values = memory if kind in (MR, MW) else regs
            if kind in (MW, RW):
                values[slot] = 19 + slot
                return 0
            return values[slot]

        rows = [event("outer-hook", a)]
        if a != b:
            rows.append(event("inner-hook", b, 1))
            if c:
                rows.append(["back", apply(a, 1)])
        return [*rows, ["nested", apply(b, 1)], event("after-hook", a),
                ["outer", apply(a, 0)], ["state", *memory, *regs]]

    if family == "error":
        return [event("before-hook", a), event("throwing-hook", a),
                ["failure", "fixture error"], ["uncommitted", 0, 0], ["retry", 0],
                event("other-kind", MR if a == RR else RR), ["other", 19 if a == RW else 0],
                ["state", 19 if a == MW else 0, 19 if a == RW else 0]]

    if family == "memory":
        base = MAX_ADDRESS if b else BASE
        value = 1 << (8 * a - 1) | 0x25
        rows = [["write", MW, base, a, value], ["prior", 0], ["read", MR, base, a, 0],
                ["scalar", value], ["undefined", False]]
        for offset, byte in enumerate(BYTES):
            rows.extend((["write", MW, (base + offset) & MAX_ADDRESS, 1, byte], ["prior", 0]))
        for offset in range(len(BYTES)):
            rows.append(["read", MR, (base + offset) & MAX_ADDRESS, 1, 0])
        rows.extend((["area", *BYTES], ["empty", 0]))
        if a < 64:
            rows.append(["too-big", f"{cpu}::setConcreteMemoryValue(): "
                         "You cannot set this concrete value (too big) to this memory access."])
        return rows

    if family == "register":
        if a:
            rows = [["set", f"{cpu}::setConcreteRegisterValue(): "
                     "You cannot set this concrete value (too big) to this register."],
                    ["committed", 7, 0, True]]
        else:
            rows = [event("write", RW), ["prior", 7, True], ["set", 0], ["committed", 19, 31, False]]
        return [*rows, event("read", RR), ["observed", 23], ["retained", 7, 7, False]]

    if family == "lifecycle":
        rows = [["unconfigured", MISSING_ARCH], event("read", MR), ["installed", 0], event("read", MR)]
        if a == 4:
            rows.append(["invalid-arch", "Architecture::setArchitecture(): Architecture not supported."])
        width = 32 if arm32 != (a == 3) else 64
        same = a in (0, 4)
        rows.append(["state", width, same, a != 1, a != 1, same, same, a == 4, 7, same,
                     arm32 and a in (0, 1, 4)])
        if a != 1:
            rows.append(event("read", MR))
        return [*rows, ["after", 42 if a == 4 else 0]]

    if family == "area-error":
        base = MAX_ADDRESS if b else BASE
        return [["write", MW, base, 1, BYTES[0]], ["write", MW, (base + 1) & MAX_ADDRESS, 1, BYTES[1]],
                ["failure", "fixture area error"], ["partial", 18, 8, 9, True, True, True],
                ["success", 101, 67, 33, False, False, False]]

    rows = [["write", MW, BASE + i, 1, value] for i, value in enumerate(BYTES)] if b else []
    if a != 2:
        return [*rows, ["write-result", 0], ["state", *BYTES, False, False, False]]
    values = BYTES.copy()
    symbolic = [True] * len(values)
    for i in range(2 if c else len(values)):
        rows.extend((["sync-read", MR, BASE + i, 1, 0], ["during", *values, *symbolic]))
        if c and i == 1:
            break
        values[i] = 64 + i
        symbolic[i] = False
    return [*rows, ["write-result", "fixture sync error" if c else 0], ["state", *values, *symbolic]]
