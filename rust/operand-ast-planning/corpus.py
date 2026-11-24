"""Independent integer and state expectations for the proposed operand AST unit."""

from itertools import product
import json

COUNTS = (0, 1, 7, 8, 31, 32, 33, 63, 64, 65, 255, 256, 2**32 - 1)
VAS_BYTES = (0, 16, 8, 4, 1, 16, 8, 4, 2, 16, 8, 4, 16, 8, 8)
LANES = (-2, -1, 0, 1, 2, 2**31 - 1)
EXTRACT = "ExtractNode::init(): The size of the extraction is higher than the child expression."
RRX_REG = "SymbolicEngine::getShiftAst(): ID_SHIFT_RRX_REG is an invalid shift operand."


def workloads():
    """Yield the complete fixture domain, including legal setter values with failing ASTs."""
    from adapter.operand_ast import ARCHES, FAMILIES, SHAPES
    for arch in ARCHES:
        for family, shape in zip(FAMILIES, SHAPES):
            for a, b, c in product(*(range(n) for n in shape)):
                yield dict(arch=arch, family=family, a=a, b=b, c=c)


def shifted(value, width, kind, count, carry=1):
    """Evaluate the source language's fixed-width shift rule using independent integers."""
    mask = (1 << width) - 1
    if kind == 0:
        return value
    if kind == 1:
        signed = value - (1 << width) if value >> (width - 1) else value
        return (signed >> min(count, width)) & mask
    if kind == 2:
        return 0 if count >= width else (value << count) & mask
    if kind == 3:
        return 0 if count >= width else value >> count
    if kind == 4:
        count %= width
        return ((value >> count) | (value << (width - count))) & mask
    return (value >> 1) | (carry << (width - 1))


def expected(req):
    """Return all ordered semantic rows without calling native code or reading frozen outputs."""
    arch, family, a, b, c = (req[key] for key in ("arch", "family", "a", "b", "c"))
    arm = arch == "arm32"
    width = 32 if arm else 64
    value = 0x81234581 if arm else 0x8123456789ABCD81
    mask = (1 << width) - 1
    cpu = "Arm32Cpu" if arm else "AArch64Cpu"
    invalid_register = cpu + "::getRegister(): Invalid register for this architecture."

    def node(label, v, bits=width, symbolic=False):
        return [label, v, bits, bool(symbolic)]

    if family in ("shift", "immediate"):
        bits = width if family == "shift" else 8 << b
        v = value if family == "shift" else 129
        mode = c if family == "shift" else 0
        count = COUNTS[b] if family == "shift" else COUNTS[c]
        symbolic = bool(mode & 1)
        if a == 10:
            return [["node", RRX_REG]]
        if a == 5 and not arm:
            return [["node", invalid_register]]
        if family == "immediate" and a in (6, 7, 8) and bits != width:
            name = {6: "Bvashr", 7: "Bvshl", 8: "Bvlshr"}[a]
            return [["node", name + "Node::init(): Must take two nodes of same size."]]
        if a >= 6:
            kind = a - 5
            count = (COUNTS[b] if family == "shift" else 3) & 255
        else:
            kind = a
            count &= (1 << bits) - 1
        rows = [node("node", shifted(v, bits, kind, count), bits, symbolic)]
        if symbolic:
            # Rotation without the mode embeds the original count as an integer.
            later_count = 1 if a >= 6 and not (a == 9 and not mode & 2) else count
            rows.append(node("retained", shifted(0x12345678, bits, kind, later_count, 0), bits, True))
        return rows
    if family == "extend":
        source = (8, 16, 32, 64)[a % 4]
        destination = (8, 16, 32, 64)[b]
        extension = (destination - source) & (2**32 - 1)
        if source > destination:
            return [["setup", "ArmOperandProperties::setExtendedSize(): invalid size of extension (integer overflow).", extension]]
        if source > width:
            return [["node", EXTRACT]]

        def extended(v):
            v &= (1 << source) - 1
            if a >= 4 and v >> (source - 1):
                v -= 1 << source
            return shifted(v & ((1 << destination) - 1), destination, 2, COUNTS[c % 13] & ((1 << destination) - 1))

        rows = [node("node", extended(value), destination, c // 13)]
        if c // 13:
            rows.append(node("retained", extended(0x12345678), destination, True))
        return rows
    if family == "vector":
        bits = 32 if arm else 128
        v = 0x0123456789ABCDEFFEDCBA9876543281 & ((1 << bits) - 1)
        size, index = VAS_BYTES[a], LANES[b]
        rows = [["properties", size, index]]
        out_bits, low = bits, 0
        if size and index != -1:
            out_bits = size * 8
            low = (index * out_bits) & (2**32 - 1)
            high = (low + out_bits - 1) & (2**32 - 1)
            if low > high:
                return rows + [["node", "ExtractNode::init(): The high bit must be greater than the low bit."]]
            if out_bits > bits or high >= bits:
                return rows + [["node", EXTRACT]]
        rows.append(node("node", (v >> low) & ((1 << out_bits) - 1), out_bits, c))
        if c:
            rows.append(node("retained", (0x12345678 >> low) & ((1 << out_bits) - 1), out_bits, True))
        return rows
    if family == "priority":
        def compute(v):
            if a == 0:
                byte = v & 255
                return shifted((byte - 256 if byte & 128 else byte) & mask, width, 2, COUNTS[b])
            return shifted(v, width, 2, COUNTS[b]) if a == 1 else v & 255
        bits = 8 if a == 2 else width
        rows = [node("node", compute(value), bits, c)]
        if c:
            rows.append(node("retained", compute(0x12345678), bits, True))
        return rows
    if family == "boundary":
        errors = {0: invalid_register, 1: EXTRACT, 3: "BvshlNode::init(): Must take two nodes of same size.",
                  4: cpu + "::getConcreteRegisterValue(): Invalid register."}
        if a == 2 and not arm:
            errors[a] = "BvshlNode::init(): Must take two nodes of same size."
        if a in errors:
            return [["node", errors[a]]]
        return [node("node", shifted(value, width, 2, 3))] if a == 2 else [node("node", 2 if a == 7 else 129, 8)]
    if family == "lea":
        if a == 3:
            return [["node", "BvmulNode::init(): Must take two nodes of same size."], ["memory", 8192, 77, width]]
        base = shifted(value, width, 2, 1) if a == 0 else (-127 & mask) if a == 2 else value
        index = 6 if a == 1 else 3
        lea = (base + 4 * index + 8) & mask
        return [node("node", lea, width, b), ["memory", lea if c else 8192, lea, width]]
    if family == "callbacks":
        return callback_expected(arm, a, b, c, value, width)
    if family == "decoded":
        if arm:
            text = ("ror r0, r1, r2", "rrx r0, r1", "add r0, r1, r2, lsl #3")[a]
            ops = [("r0", 0, 0, 0, -1, value, 32), ("r1", 0, 0, 0, -1, 3, 32)]
            if a != 1:
                ops.append(("r2", 2 if a == 2 else 0, 0, 0, -1, 0, 32))
        elif a == 1:
            text = "mov w10, v1.s[0]"
            ops = [("w10", 0, 0, 0, -1, 0, 32), ("v1", 0, 0, 0, 0, 0, 128)]
        else:
            text = "add x0, x1, w2, sxtw" if a == 0 else "add x0, x1, x2, lsl #3"
            ops = [("x0", 0, 0, 0, -1, value, 64), ("x1", 0, 0, 0, -1, 3, 64),
                   ("w2" if a == 0 else "x2", 2 if a == 2 else 0, 7 if a == 0 else 0, 0, -1, 0, 64)]
        rows = [["decode", text]]
        for name, shift, extend, vas, index, v, bits in ops:
            rows += [["operand", name, shift, extend, vas, index], node("node", v, bits)]
        return rows
    raise AssertionError(family)


def callback_expected(arm, kind, action, symbolic, initial, width):
    """Model ordered callbacks, symbolic ownership and suppression across two AST reads."""
    base, aux = ("r0", "r1") if arm else ("x0", "x1")
    physical = initial
    owner = bool(symbolic)
    owner_value = initial
    suppressed = False
    rows = []
    for label in ("node", "second"):
        for primary in (True, False):
            if not primary and kind == 2:
                break
            if not primary and kind == 1 and not arm:
                rows.append([label, "AArch64Cpu::getRegister(): Invalid register for this architecture."])
                break
            if not suppressed:
                rows.append(["read", base if primary else aux if kind == 0 else "c", physical if primary else 3 if kind == 0 else 1])
                if primary:
                    if action == 4:
                        owner = True
                        owner_value = physical
                    if action == 5:
                        owner = False
                else:
                    if action == 1:
                        physical, owner = 0x12345678, False
                    if action == 6 and owner:
                        physical = owner_value = 0x12345678
                    if action == 7:
                        owner = False
                if (action == 3 and primary) or (action == 2 and not primary):
                    suppressed = True
                    rows.append([label, "operand read failure"])
                    break
            if primary:
                source, source_owner = owner_value if owner else physical, owner
            elif action == 6 and source_owner and not suppressed:
                source = owner_value
        else:
            primary = False
        if rows[-1][0] == label:
            continue
        # A register-count or carry reference keeps the final graph symbolic even after
        # the source owner was removed by the later read callback.
        graph_symbolic = source_owner or (symbolic and kind != 2)
        result = shifted(source, width, 5 if kind == 1 else 2, 3 if kind == 0 else 1)
        rows.append([label, result, width, bool(graph_symbolic)])
    rows.append(["physical", physical, 3])
    return rows


def invalid_requests():
    """Cover JSON shape, scalar kinds, enums and every fixture dimension boundary."""
    from adapter.operand_ast import FAMILIES, SHAPES
    base = dict(arch="arm32", family="shift", a=0, b=0, c=0)
    values = ["", "{", "null", "[]", "true", '"text"', "NaN"]
    for key in base:
        values.append(json.dumps({k: v for k, v in base.items() if k != key}))
        for bad in (None, False, [], {}, "invalid", 0.0):
            values.append(json.dumps(base | {key: bad}))
    values.append(json.dumps(base | {"extra": 1}))
    for family, shape in zip(FAMILIES, SHAPES):
        for key, limit in zip(("a", "b", "c"), shape):
            for value in (-1, limit, 2**64):
                values.append(json.dumps(base | {"family": family, key: value}))
    return list(dict.fromkeys(values))


def supplemental_workloads():
    """Yield small additional witnesses without changing the initial frozen fixture domain."""
    from adapter.operand_ast import ARCHES, WITNESSES, WITNESS_SHAPES
    for arch in ARCHES:
        for family, shape in zip(WITNESSES, WITNESS_SHAPES):
            for a, b, c in product(*(range(n) for n in shape)):
                yield dict(arch=arch, family=family, a=a, b=b, c=c)


def supplemental_expected(req):
    """Compute nonzero decoder, count-hook and optimization witnesses independently."""
    arch, family, a, b, c = (req[key] for key in ("arch", "family", "a", "b", "c"))
    arm = arch == "arm32"
    width, value = (32, 0x81234581) if arm else (64, 0x8123456789ABCD81)
    if family == "mode-witness":
        if a == 0:
            return expected(req | dict(family="shift", a=9, b=2, c=c | (2 if b & 4 else 0)))
        if a == 1:
            return expected(req | dict(family="extend", a=4, b=3, c=c * 13 + 1))
        return expected(req | dict(family="vector", a=4, b=2))
    if family == "decoded-witness":
        rows = expected(req | dict(family="decoded"))
        name = None
        for row in rows:
            if row[0] == "operand":
                name = row[1]
            if row[0] != "node":
                continue
            if name in ("r1", "x1"):
                row[1] = value
            elif name == "r2":
                row[1] = 24 if a == 2 else 0x80000003
            elif name == "x2":
                row[1] = 0x80000003 << 3
            elif name == "w2":
                row[1] = 0xFFFFFFFF80000003
            elif name == "v1":
                row[1] = (1 << 96) | 0x89ABCDEF
        return rows
    base, aux = ("r0", "r1") if arm else ("x0", "x1")
    rows = [["read", base, value]]
    if a and not arm:
        return rows + [["node", "AArch64Cpu::getRegister(): Invalid register for this architecture."], ["physical", value, 3]]
    rows.append(["read", "c" if a else aux, 1 if a else 3])
    count = (1 if a else 3) if b == 2 else (0 if a else 5)
    result = shifted(value, width, 5 if a else 2, count, count)
    symbolized = c or b == 1
    return rows + [["node", result, width, bool(symbolized)], ["physical", value, 3 if a or b == 2 else 5]]
