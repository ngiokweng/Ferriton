"""Generate native witnesses and derive arithmetic, ownership and publication invariants."""

from itertools import product
import json

ARCHES = ("arm32", "aarch64")
SHAPES = {"memory": (8, 10, 6), "callback": (13, 3, 2), "wrapper": (4, 4, 2),
          "failure": (12, 2, 1), "sequence": (4, 3, 2)}
SIZES = (1, 2, 4, 8, 10, 16, 32, 64)
EXTRACT_ERROR = "ExtractNode::init(): The size of the extraction is higher than the child expression."
ENGINE_ERROR = "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first."
OPERAND_ERROR = "SymbolicEngine::createSymbolicExpression(): Invalid operand."


def workloads():
    """Yield all bounded architecture, family and parameter combinations."""
    for arch in ARCHES:
        for family, shape in SHAPES.items():
            for a, b, c in product(*(range(n) for n in shape)):
                yield dict(arch=arch, family=family, a=a, b=b, c=c)


def invalid_requests():
    """Yield malformed transport cases without invoking undefined native operations."""
    base = dict(arch="arm32", family="memory", a=0, b=0, c=0)
    yield from ("", "{", "null", "true", "[]", "0", '"text"', "NaN")
    for key in base:
        value = base.copy()
        del value[key]
        yield json.dumps(value)
    yield json.dumps(base | {"extra": 0})
    for family, shape in SHAPES.items():
        for key, limit in zip(("a", "b", "c"), shape):
            for value in (-1, limit, 1.0, True, None, "0", [], {}):
                yield json.dumps(base | {"family": family, key: value})
    for key in ("arch", "family"):
        for value in (None, [], {}, 1, True, "unknown", "ARM32", "\ud800"):
            yield json.dumps(base | {key: value})


def source_value(size, source):
    """Compute the independent little-endian payload and original node width."""
    width = size * 8 - (source == 3) + (8 if source >= 4 and size < 64 else 0)
    value = sum(((n * 37 + 0x5a) & 255) << (n * 8) for n in range(size))
    value &= (1 << width) - 1
    if source == 2 and size > 1:
        value = 0x5a
    if source == 5 and size < 64:
        value |= 1 << (size * 8)
    return value, width


def validate(request, rows):
    """Assert source-derived invariants; exact printer strings remain regression evidence."""
    checks = 0

    def require(condition, detail):
        nonlocal checks
        checks += 1
        assert condition, (request, detail, rows)

    def found(label):
        return [row for row in rows if row[0] == label]

    def one(label):
        values = found(label)
        require(len(values) == 1, (label, "one row"))
        return values[0]

    family, arch = request["family"], request["arch"]
    a, b, c = (request[key] for key in ("a", "b", "c"))
    cpu = "Arm32Cpu" if arch == "arm32" else "AArch64Cpu"
    bits = 32 if arch == "arm32" else 64
    require(isinstance(rows, list) and bool(rows) and not found("fixture-error"), "native fixture completed")
    state = one("state")
    attached = found("attached")
    require(state[1] == state[3] == 0, "creation adds no loads or immediate reads")
    require(state[2] == len(found("read")) and state[4] == len(found("store")), "effect cardinalities")
    require(state[5] == len(found("written")) and state[6] == len(attached), "write/vector cardinalities")
    live = [row[1] for row in found("live")]
    require(live == sorted(set(live)), "sorted unique live IDs")
    require(one("next-id")[1] > max(live, default=-1), "next ID exceeds every live ID")
    for offset, row in enumerate(rows):
        if row[0] not in ("attached", "result"):
            continue
        require(len(row) == 12 and row[2] in (0, 1, 2), "complete expression metadata")
        for representation in range(3):
            printed = rows[offset + representation + 1]
            require(printed[:4] == ["print", row[0], row[1], representation] and bool(printed[4]), "all three native printers")
    if family != "sequence":
        for row in attached:
            require(row[1] in live, "attached IDs remain live")
    for store in found("store"):
        require(store[3] is True and (store[4] is True or family == "sequence"), "store retains exact operand LEA and input node")

    if family == "memory":
        size = SIZES[a]
        value, width = source_value(size, c)
        array = b in (2, 3, 6, 9)
        aligned = b in (1, 5, 8)
        initial = size + 1 if array else 0
        extra = int(c == 2 and size > 1 and b >= 4)
        start = initial + (1 + extra if aligned else 0)
        short = c == 3
        overflow = c == 5 and size < 64
        require(one("request") == ["request", 0x1000, size, value, width, c == 1, True], "payload and operand model")
        require(bool(found("error")) == (short or overflow), "narrow/late overflow domain")
        cache = aligned and (b != 8 or c == 1)
        readback = one("readback")
        expected_readback = value if cache else 0x11 if short else value & ((1 << (size * 8)) - 1)
        require(readback[2:4] == [expected_readback, width if cache else size * 8] and (readback[1] or not cache), "aligned cache root identity and width, mode filtering and low-byte fallback")
        if aligned:
            # Optimized CONCAT(EXTRACT(...)) can also recover the same root without a
            # cache; liveness of the un-attached aligned owner distinguishes the cache.
            require((initial + extra in live) == cache, "ONLY_ON_SYMBOLIZED filters strong aligned-cache owner")
        if short:
            require(found("error") == [["error", EXTRACT_ERROR]], "exact early extraction failure")
            require(state[1:] == [0, 0, 0, 0, 0, 0] and one("physical")[1] == 0x11, "extraction failure precedes effects and physical write")
            require(all(len(row) == 3 and row[2] == -1 for row in found("cell")), "early failure publishes no byte owners")
            require(one("next-id")[1] == initial + int(aligned), "only prior array seed/aligned allocation consumed IDs")
        else:
            require(state[2:6] == [2, 0, 1, 0], "implicit reads precede one explicit store")
            names = ("r1", "r2") if arch == "arm32" else ("x1", "x2")
            require(found("read") == [["read", names[0], 0x1000, bits], ["read", names[1], 4, bits]], "ordered base/index input values")
            require(one("store") == ["store", 0x1000, size, True, True, value, width], "original width and node retained in store")
            require(one("physical")[1] == (0x11 if overflow else value), "late validation/captured physical value")
            for offset, cell in enumerate(found("cell")):
                require(cell[:8] == ["cell", offset, start + size - 1 - offset, array, (value >> (8 * offset)) & 255, 8, 0x1000 + offset, 1], "descending byte allocation, little-endian extraction and origin")
            indexes = found("store-index")
            require(len(indexes) == (size if array else 0), "array index count")
            for row in indexes:
                require(row == ["store-index", row[1], 0x1000 + row[1], bits, b in (3, 6, 9)], "store indexing concrete/symbolic mode")
            if overflow:
                require(found("error") == [["error", cpu + "::setConcreteMemoryValue(): You cannot set this concrete value (too big) to this memory access."]], "exact late CPU error")
                require(not attached and one("next-id")[1] == start + size, "late error allocates no original and attaches nothing")
            else:
                tail = start + size + (extra if not aligned else 0)
                require([row[1] for row in attached] == list(range(start, tail + 1)), "aligned auxiliaries excluded; ordered live new attachments")
                result = one("result")
                require(result[1:6] == [tail, 0, 0x1000, size, "Original memory access - memory comment"], "final original-store identity/comment/origin")
                require(result[6:12] == [0x400, "0x400: fixture memory write", value, width, c == 1, False], "final original metadata/value/width")
                require(one("returned-input")[1] is True and one("next-id")[1] == tail + 1, "original root identity and consumed IDs")

    elif family == "callback":
        initial_value, _ = source_value(4, 1)
        failed_read = a == 9 and c == 1
        failed_write = a == 1
        require(bool(found("error")) == (failed_read or failed_write), "callback error boundary")
        hooks = found("set-hook")
        require(len(hooks) == int(not failed_read), "one memory setter callback after successful implicit reads")
        if hooks:
            captured = 1 if a == 12 and c else initial_value
            require(hooks[0] == ["set-hook", 0x1000, 4, captured, 0x11, 4, 2 * c, 1, 0], "installed owners, completed reads/store, no attachments and old physical memory at callback")
        require(state[2:6] == [0 if failed_read else 2 * c, 0, 0 if failed_read else 1, 0], "partial instruction effects")
        if failed_read or failed_write:
            require(one("physical")[1] == 0x11 and not attached and not found("result"), "failure keeps old physical state without outer attachment")
            require(found("error") == [["error", "implicit register read failure" if failed_read else "memory write failure"]], "exact callback error")
            if failed_write:
                require(one("set-probe") == ["set-probe", 3] and not found("set-probe-error"), "write suppression sticky after throw")
            else:
                require(one("get-probe") == ["get-probe", 0x1000] and not found("get-probe-error"), "read suppression sticky after throw")
        else:
            evaluated = 1 if a == 2 or (a == 12 and c) else initial_value
            captured = 1 if a == 12 and c else initial_value
            require(one("physical")[1] == captured, "outer physical write uses captured value")
            result = one("result")
            require(result[2:6] == [0, 0x1000, 4, "Original memory access - outer"] and result[8:11] == [evaluated, 32, True], "late original expression sees live variable updates")
            require(result[6:8] == ([0x600, "0x600: callback metadata"] if a == 6 else [0x400, "0x400: fixture memory write"]), "late instruction metadata")
            require(result[1] == max(row[1] for row in attached) and one("returned-input")[1] is True, "final allocation wins return and aliases input")
            if a == 4:
                ids = [row[1] for row in attached]
                require(len(ids) > len(set(ids)), "nested volatile tail appears twice through shared attachment")
            if a in (5, 8):
                require(all(row[2] == -1 for row in found("cell")), "callback concretization survives raw outer write")
            if a not in (5, 7, 8):
                for cell in found("cell"):
                    require(cell[4] == (evaluated >> (cell[1] * 8)) & 255, "live source mutation reaches installed byte roots")
        require(one("lea") == ["lea", 0x1000, 0x2000 if a == 10 and c else 0x1000 if c else 0, a == 11], "memory-write callback leaves physical address while live LEA/taint mutation survives")
        for index in found("store-index"):
            require(index[2] == (0x2000 if a == 10 and c and b == 2 else 0x1000) + index[1], "symbolic store index reevaluates live LEA")

    elif family == "wrapper":
        value, width = source_value(4, c)
        if a == 0:
            require(not found("error") and state[2:6] == [2, 0, 1, 0], "memory wrapper delegates complete memory creation")
            require(one("physical")[1] == value and one("result")[8:10] == [value, width], "memory wrapper result")
        elif a == 1:
            require(not found("error") and state[2:6] == [0, 0, 0, 1], "register wrapper delegates complete register creation")
            require(one("register-physical")[1] == value and one("physical")[1] == 0x11, "register wrapper synchronizes only register")
            require(one("result")[9] == bits and one("written")[2] is True, "canonical parent width and original written input")
        else:
            message = OPERAND_ERROR if a == 2 else cpu + "::getRegister(): Invalid register for this architecture."
            require(found("error") == [["error", message]] and state[1:] == [0, 0, 0, 0, 0, 0], "invalid immediate/register wrapper fails without effects")

    elif family == "failure":
        messages = {0: ENGINE_ERROR, 1: ENGINE_ERROR, 2: EXTRACT_ERROR, 3: OPERAND_ERROR,
                    4: cpu + "::getRegister(): Invalid register for this architecture.",
                    5: cpu + "::setConcreteMemoryValue(): Invalid size memory.",
                    8: "BvaddNode::init(): Must take two nodes of same size."}
        if a in messages:
            require(found("error") == [["error", messages[a]]], "exact safe failure")
            require(state[1:] == ([0, 0, 0, 1, 0, 0] if a == 5 else [0, 0, 0, 0, 0, 0]), "failure publication phase")
            require(not attached, "failed operation does not attach")
        elif a in (6, 7):
            size, value, width = (3, 0x765432, 24) if a == 6 else (2, 0x7654, 16)
            require(not found("error") and one("physical")[1] == value, "custom byte size accepted by native scalar setter")
            require(one("store")[1:3] == [0x1000, size] and one("result")[8:10] == [value, width], "custom operand retains independent metadata and root width")
            require(one("custom-memory")[3] == (24 if a == 6 else 21), "non-byte-aligned bit metadata preserved")
        else:
            value, _ = source_value(4, 0)
            require(not found("error") and one("physical")[1] == value, "lazy/wrapped/segment witness succeeds")
            if a == 9:
                require([row[1] for row in attached] == list(range(6)), "fresh array creation attaches lazy volatile array then bytes and original")
                require(attached[0][2] == 2 and attached[0][9] == 0, "lazy array has volatile zero-width root")
            if a == 10:
                require([row[6] for row in found("cell")] == [0xfffffffffffffffe, 0xffffffffffffffff, 0, 1], "byte origins wrap at u64 boundary")
            if a == 11:
                names = ("r1", "r2", "r3") if arch == "arm32" else ("x1", "x2", "x3")
                require(found("read") == [["read", names[0], 0x1000, bits], ["read", names[1], 4, bits], ["read", names[2], 8, bits]], "valid segment joins implicit read effects without constructing segment LEA")

    elif family == "sequence":
        first, _ = source_value(4, c)
        size = (1, 2, 4, 8)[a]
        start = a & 1
        require(not found("error") and one("first-physical")[1] == first, "first store succeeded")
        for area in found("area"):
            offset = area[1]
            expected = ((0xa5 >> ((offset - start) * 8)) & 255) if start <= offset < start + size else ((first >> (offset * 8)) & 255) if offset < 4 else 0
            require(area[2] == expected, "overlapping stores preserve unaffected physical bytes")
            require((area[3] >= 0) == (offset < 4 or start <= offset < start + size), "overlap retains exactly covered symbolic byte owners")
        require(len(found("result")) == 2 and state[2] == 0, "both results retained without LEA reads")
        if a == 2:
            require(found("store") == [["store", 0x1000, 4, True, False, first, 32],
                                       ["store", 0x1000, 4, True, True, 0xa5, 32]],
                    "ADR-029 equivalent-key membership retains old/current identity and values")
        require(all(row[6] == (0x500 if row[5].endswith("second") else 0x400) for row in attached), "old attachment metadata survives later store")
        expected_window = sum(row[2] << (row[1] * 8) for row in found("area") if row[1] < 4)
        require(one("window")[1:3] == [expected_window, 32], "overlapping write invalidates old aligned root before original-window read")
    return checks
