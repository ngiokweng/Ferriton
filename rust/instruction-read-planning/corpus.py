"""Independent integer/effect expectations for instruction-aware ARM AST reads."""

from itertools import product
import json

OLD = 0x44332211
NEW = 0x88776655
SIZES = (1, 2, 4, 8, 10, 16, 32, 64)


def workloads():
    """Yield every scenario in the bounded native fixture domain."""
    from adapter.instruction_read import ARCHES, FAMILIES, SHAPES
    for arch, (family, shape) in product(ARCHES, zip(FAMILIES, SHAPES)):
        for a, b, c in product(*(range(n) for n in shape)):
            yield dict(arch=arch, family=family, a=a, b=b, c=c)


def state(loads=0, reads=0, immediates=0):
    """Describe instruction effects; reads allocate no instruction expressions or writes."""
    return ["state", loads, reads, immediates, 0, 0, 0]


def expected(req):
    """Compute ordered semantic observations without loading native code or frozen output."""
    arch, family, a, b, c = (req[k] for k in ("arch", "family", "a", "b", "c"))
    arm = arch == "arm32"
    width = 32 if arm else 64
    base, index, segment = ("r0", "r1", "r2") if arm else ("x0", "x1", "x2")

    def read(name, value, symbolic=False, shift=0, extend=0, bits=None):
        return ["read", name, shift, extend, value, width if bits is None else bits, bool(symbolic)]

    def load(address=0x100, size=4, lea=False, value=OLD, symbolic=False):
        return ["load", address, size, lea, value, size * 8, bool(symbolic)]

    if family == "scalar":
        symbolic = bool(c & 1)
        immediate = a in (0, 4)
        value = 3 if a == 0 else 48 if a == 4 else 0x1000 if a == 2 else 0 if a == 3 else 4 if a == 5 and arm else 0x100
        bits = 32 if a == 5 else width
        sym = symbolic and a != 0
        rows = [["result", value, bits, sym], state(0, int(b and not immediate), int(b and immediate))]
        if b:
            if immediate:
                rows.append(["immediate", 3, width // 8, 7 if a == 4 else 0, value, bits, sym])
            else:
                name = index if a == 5 and arm else "w0" if a == 5 else base
                rows.append(read(name, value, sym, 7 if a == 2 else 0, 5 if a == 3 else 0, bits))
        return rows
    if family == "memory":
        symbolic, aware = bool(c & 1), bool(c & 4)
        size = SIZES[a]
        value = 0 if b in (2, 3) and not symbolic else OLD & ((1 << (size * 8)) - 1)
        rows = [["result", value, size * 8, symbolic], ["operand", 0x100, size, False], state(int(aware), 2 if aware else 0)]
        if aware:
            rows += [load(size=size, value=value, symbolic=symbolic), read(base, 0x100, symbolic), read(index, 4, symbolic)]
        return rows
    if family == "implicit":
        names = ([segment] if a == 3 else []) + ([] if a in (1, 5) else ["pc" if a == 7 else base]) + ([] if a in (0, 5) else [base if a == 4 else index])
        hooks = [["reg-hook", name] for name in names]
        if a == 6:
            hooks.append(["reg-hook", segment])
        effects = []
        for name in names:
            value = {base: 0x100, index: 4, segment: 9, "pc": 0x300}[name]
            effects.append(read(name, value << 9 if a == 6 and name == index else value,
                                bool(b) and name != "pc", 7 if a == 6 and name == index else 0))
        # Native register IDs follow these spec positions; callback order is separate.
        effects.sort(key=lambda row: {base: 0, index: 1, segment: 2, "pc": 3}[row[1]])
        return hooks + [["result", OLD, 32, False], state(1, len(names)), load()] + effects
    if family == "callbacks":
        symbolic = bool(b)
        hooks = [["mem-hook", 0x100, 4]]
        if a == 0:
            hooks += [["reg-hook", base], ["reg-hook", index]]
        stages = [segment, base, index] if a == 6 else [base, index]
        completed = []
        if a != 1:
            for name in stages:
                hooks.append(["reg-hook", name])
                if (a == 2 and name == base) or (a == 3 and name == index) or a == 6:
                    break
                if a == 5 and name == base and b == 3:
                    hooks += [["mem-hook", at, 1] for at in range(0x100, 0x104)]
                completed.append(name)
        address = 0x200 if a == 0 else 0x100
        physical = 0x1fc if a == 0 else 0x200 if a == 4 else 0x100
        value = NEW if a == 0 and b in (0, 3) else OLD
        rows = hooks + ([["result", "memory hook failure" if a == 1 else "register hook failure"]] if a in (1, 2, 3, 6) else [["result", value, 32, symbolic]])
        rows += [["operand", address, 4, a == 0], state(int(a != 1), len(completed))]
        if a != 1:
            rows.append(load(address=address, lea=a == 0, value=value, symbolic=symbolic))
            rows += [read(name, physical if name == base else 4) for name in completed]
        if a != 1:
            rows.append(["mem-hook", 0x100, 4])
        rows.append(["probe-memory", 0x55667788 if a == 5 else OLD])
        for name in (base, index):
            if a not in (2, 3, 6):
                rows.append(["reg-hook", name])
                if a == 5 and name == base and b == 3:
                    rows += [["mem-hook", at, 1] for at in range(0x100, 0x104)]
            rows.append(["probe-register", name, physical if name == base else 4])
        return rows
    if family == "failure":
        cpu = "Arm32Cpu" if arm else "AArch64Cpu"
        if a == 0:
            return [["result", 0, 1, False], state(0, 0, b)] + ([["immediate", 0, 0, 0, 0, 1, False]] if b else [])
        if a == 3 and arm:
            return [["result", 128, 32, False], state(0, b)] + ([read(base, 128, shift=5)] if b else [])
        error = (f"{cpu}::getConcreteRegisterValue(): Invalid register." if a in (1, 6) else
                 f"{cpu}::getConcreteMemoryValue(): Invalid size memory." if a == 2 else
                 "AArch64Cpu::getRegister(): Invalid register for this architecture." if a == 3 else
                 "SymbolicEngine::getShiftAst(): ID_SHIFT_RRX_REG is an invalid shift operand." if a == 4 else
                 "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first.")
        return [["result", error], state()]
    if family == "identity":
        bits = width if a == 0 else 32
        value = 0x100 if a == 0 else 3 if a == 1 else OLD
        symbolic = bool(b) and a != 1
        same = bool(b) and a == 2
        count = 1 if same else 2
        effects = state(count if a == 2 else 0, count if a == 0 else 0, count if a == 1 else 0)
        retained = 0x12345678 if symbolic else value
        return [["first", value, bits, symbolic], ["second", value, bits, symbolic], ["same-node", same], effects,
                ["retained-first", retained, bits, symbolic], ["retained-second", retained, bits, symbolic]]
    if family == "wrapping":
        address = ((1 << 64) - 1, (1 << 64) - 2, 0)[a]
        return [["result", OLD, 32, bool(c)], state(1), load(address=address, symbolic=c)]
    if family == "live-index":
        value = NEW if a == 2 else OLD
        result = ["result", "register hook failure"] if b else ["result", value, 32, True]
        rows = [["reg-hook", base], result, ["lea", 0x200], state(1, int(not b)), load(lea=True, value=value, symbolic=True)]
        if not b:
            rows.append(read(base, 0x200, True))
        # One register expression + four bytes; array history also keeps its five roots.
        rows.append(["registry", 5 if a == 0 else 10, 2])
        return rows
    raise AssertionError(family)


def invalid_requests():
    """Cover strict JSON kinds, shape, enums and each dimension's boundaries."""
    from adapter.instruction_read import FAMILIES, SHAPES
    base = dict(arch="arm32", family="scalar", a=0, b=0, c=0)
    cases = ["", "{", "null", "[]", "true", '"text"', "NaN"]
    for key in base:
        cases.append(json.dumps({k: v for k, v in base.items() if k != key}))
        for bad in (None, False, [], {}, "invalid", 0.0):
            cases.append(json.dumps(base | {key: bad}))
    cases.append(json.dumps(base | {"extra": 1}))
    for family, shape in zip(FAMILIES, SHAPES):
        for key, limit in zip(("a", "b", "c"), shape):
            for bad in (-1, limit, 2**64):
                cases.append(json.dumps(base | {"family": family, key: bad}))
    return list(dict.fromkeys(cases))
