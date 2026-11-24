"""Generate finite native witnesses and check source-derived arithmetic and state invariants."""

from itertools import product
import json

ARCHES = ("arm32", "aarch64")
SHAPES = {"register": (12, 4, 4), "volatile": (8, 2, 2), "callback": (11, 3, 2),
          "failure": (7, 2, 1), "sequence": (4, 2, 2)}
SEED = 0x1122334455667788
SIZE_ERROR = "SymbolicEngine::assignSymbolicExpressionToRegister(): The size of the symbolic expression is not equal to the target register."
ENGINE_ERROR = "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first."


def workloads():
    """Yield every supported architecture/family/scenario combination."""
    for arch in ARCHES:
        for family, shape in SHAPES.items():
            for a, b, c in product(*(range(n) for n in shape)):
                yield dict(arch=arch, family=family, a=a, b=b, c=c)


def invalid_requests():
    """Return malformed transport witnesses without invoking native undefined behavior."""
    base = dict(arch="arm32", family="register", a=0, b=0, c=0)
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


def register_spec(arch, kind):
    """Return the fixture's destination name, parent, width, parent width and low offset."""
    if arch == "aarch64":
        names = ("x0", "w0", "q0", "d0", "s0", "h0", "b0", "v0", "xzr", "wzr", "c", "unknown")
        parents = ("x0", "x0", "q0", "q0", "q0", "q0", "q0", "q0", "xzr", "xzr", "c", "unknown")
        bits = (64, 32, 128, 64, 32, 16, 8, 128, 64, 32, 1, 32)
        parent_bits = (64, 64, 128, 128, 128, 128, 128, 128, 64, 64, 1, 32)
        return names[kind], parents[kind], bits[kind], parent_bits[kind], 0
    names = ("r0", "r1", "sp", "pc", "c", "n", "z", "apsr", "low-byte", "high-byte", "low-word", "unknown")
    bits = (32, 32, 32, 32, 1, 1, 1, 32, 8, 8, 16, 32)
    return names[kind], names[kind] if kind < 8 else "r0", bits[kind], bits[kind] if kind < 8 else 32, 8 if kind == 9 else 0


def inserted(arch, kind, value):
    """Calculate the native assignment value independently of the graph implementation."""
    _, _, bits, parent_bits, low = register_spec(arch, kind)
    if bits in (8, 16):
        preserved = SEED & ((1 << parent_bits) - 1)
        mask = ((1 << bits) - 1) << low
        return (preserved & ~mask) | (value << low)
    return value


def validate(request, rows):
    """Check arithmetic, effects, ownership and ordering; return the number of assertions."""
    checks = 0

    def require(condition, detail):
        nonlocal checks
        checks += 1
        assert condition, (request, detail, rows)

    def all_rows(label):
        return [row for row in rows if row[0] == label]

    def one(label):
        found = all_rows(label)
        require(len(found) == 1, (label, "expected one row"))
        return found[0]

    require(isinstance(rows, list) and bool(rows), "observation list")
    require(not all_rows("fixture-error"), "fixture completed")
    state = one("state")
    attached = all_rows("attached")
    require(state[1:5] == [0, 0, 0, 0], "creation adds no instruction read/load/store")
    require(state[6] == len(attached), "vector size")
    live = [row[1] for row in all_rows("live")]
    require(live == sorted(set(live)), "portable sorted registry IDs")
    require(one("next-id")[1] > max(live, default=-1), "consumed IDs monotonic")
    for position, row in enumerate(rows):
        if row[0] not in ("result", "attached", "owned"):
            continue
        require(len(row) == 11 and row[2] in (1, 2), "complete expression metadata")
        require(row[10] is False, "creation does not propagate taint")
        if row[0] == "attached":
            require(row[1] in live or request["family"] == "sequence", "attached owner remains live unless explicitly removed")
        for rep in range(3):
            printed = rows[position + rep + 1]
            require(printed[:4] == ["print", row[0], row[1], rep] and isinstance(printed[4], str) and bool(printed[4]), "three printer forms")
    a, b, c = (request[key] for key in ("a", "b", "c"))
    arch, family = request["arch"], request["family"]
    errors = all_rows("error")
    if family == "register":
        name, parent, bits, parent_bits, _ = register_spec(arch, a)
        mutable = not (arch == "aarch64" and a in (8, 9))
        require(one("destination") == ["destination", name, bits, parent_bits, mutable], "destination metadata")
        failed = a == 11 or (bits in (1, 8, 16) and b >= 2)
        require(bool(errors) == failed, "register failure domain")
        require(state[5] == (0 if failed else 1), "write published only after assignment")
        if failed:
            message = ("Arm32Cpu" if arch == "arm32" else "AArch64Cpu") + "::getRegister(): Invalid register for this architecture." if a == 11 else SIZE_ERROR
            require(errors == [["error", message]], "exact assignment error")
        else:
            result = one("result")
            require(result[2:4] == [1, parent] and result[5:7] == [0x400, "0x400: fixture write"], "parent origin and metadata")
            require(result[7] == inserted(arch, a, 0x5a & ((1 << bits) - 1)) and result[8] == parent_bits, "parent insertion value and width")
            require(one("written") == ["written", name, 2 if c & 2 else 0, 3 if c & 2 else 0,
                                       0x5a & ((1 << (bits if b < 2 else (bits - 1 if b == 2 else parent_bits + 1))) - 1),
                                       bits if b < 2 else (bits - 1 if b == 2 else parent_bits + 1), True], "original decorated destination/input retained")
            require(one("physical")[1] == (result[7] if mutable else 0), "raw physical synchronization")
            require(one("owner")[1:] == ([result[1], True] if mutable else [-1, False]), "mutable/immutable symbolic owner")
    elif family == "volatile":
        require(not errors and state[5] == 0, "volatile has no write")
        result = one("result")
        value = 0xff80 if a in (3, 4) else 0x5a
        width = 512 if a == 6 else 24 if a == 4 else 16 if a in (2, 3, 5, 7) else 8
        require(result[2:5] == [2, "unknown", "unicode é\0tail"], "volatile type/origin and full comment bytes")
        require(result[7:10] == [value, width, a in (1, 5)], "volatile value/width/symbolization")
        extensions = (2 if a == 4 else 1 if a in (2, 3) else 0) if b else 0
        require([row[1] for row in attached] == list(range(c)) + list(range(c + (a == 7), c + (a == 7) + extensions + 1)), "optimized auxiliary attachment IDs")
        require(one("returned-input")[1] is True, "volatile root identity")
        for row in attached:
            require(row[5] == (0x300 if c and row[1] == 0 else 0x400), "old instruction metadata retained")
    elif family == "callback":
        kind = (0 if b == 0 else 5 if b == 1 else 8) if arch == "aarch64" else (0 if b == 0 else 8 if b == 1 else 4)
        _, parent, bits, parent_bits, _ = register_spec(arch, kind)
        mutable = not (arch == "aarch64" and b == 2)
        before = (SEED & ((1 << parent_bits) - 1)) if mutable else 0
        payload = 0x5a & ((1 << bits) - 1)
        captured = inserted(arch, kind, payload)
        failed_read = a == 6 and b == 1
        failed_write = a in (1, 7) and mutable
        require(bool(errors) == (failed_read or failed_write), "callback failure boundary")
        require(state[5] == (0 if errors else 1), "callback failure precedes written effect")
        hooks = [row for row in rows[:rows.index(state)] if row[0] == "set-hook"]
        require(len(hooks) == int(mutable and not failed_read), "one raw write dispatch; recursive SET suppressed")
        if hooks:
            require(hooks[0] == ["set-hook", parent, captured, c, before, 0, c], "new owner, old concrete value and prior effects at callback")
        if errors:
            require(errors[0][1] == ("parent read failure" if failed_read else "register write failure" if a == 1 else "write failure after allocation"), "exact callback failure")
            require(one("physical")[1] == before, "failed callback does not write physical value")
            require([row[1] for row in attached] == list(range(c)), "failed callback adds no outer attachments")
            if failed_write:
                require(one("owner")[1] == c, "failed write retains installed owner")
                require(one("owned")[5:7] == [(1 << 64) - 1, ""], "unattached owner keeps unstamped metadata")
                require(one("set-probe")[1] == 1 and not all_rows("set-probe-error"), "write suppression remains sticky after exception")
            if failed_read:
                require(len(all_rows("get-hook")) == 1 and not all_rows("get-probe-error"), "read suppression remains sticky after exception")
        else:
            require(one("physical")[1] == (captured if mutable else 0), "captured physical write survives callback mutations")
            ids = list(range(c))
            if not mutable:
                ids += [c]
            elif a == 3:
                ids += [c + 1, c, c + 1]
            elif a in (2, 9):
                ids += [c, c + 1]
            elif a == 10:
                ids += [] if c else [1]
            else:
                ids += [c]
            require([row[1] for row in attached] == ids, "live IDs, nested duplicates and removed-ID fallback")
            require(one("result")[1] == ids[-1], "return uses instruction vector tail")
            owner = -1 if not mutable or a in (4, 10) else c + 1 if a == 9 else c
            require(one("owner")[1] == owner, "outer call preserves callback owner replacement/removal")
            if mutable and a == 8:
                require(one("owned")[7] == inserted(arch, kind, 1) and one("written")[4] == 1, "live AST changes while physical write uses captured value")
            if mutable and a == 9:
                require(one("owned")[7] == before, "replacement symbolic owner retains callback-time value")
    elif family == "failure":
        require(state[5] == 0, "failure/volatile path adds no write")
        if a in (0, 1):
            require(errors == [["error", ENGINE_ERROR]], "undefined symbolic engine")
        elif a in (2, 3):
            prefix = "Arm32Cpu" if arch == "arm32" else "AArch64Cpu"
            require(errors == [["error", prefix + "::getRegister(): Invalid register for this architecture."]], "invalid/foreign parent register")
        elif a == 4:
            require(errors == [["error", "SymbolicSimplification::simplify(): node cannot be null."]], "safe null failure before optimization")
            require(one("next-id")[1] == 1, "null allocation consumes ID")
        elif a == 5:
            require(errors == [["error", "SymbolicEngine::insertSubRegisterInParent(): Invalid register size."]], "unsupported public register size")
        else:
            require(not errors and one("result")[7:9] == [1, 1], "volatile logical node supported")
    elif family == "sequence":
        require(not errors and len(all_rows("result")) == 2, "two completed calls")
        # The same input handle deduplicates equal destination effects.
        require(state[5] == 1, "same operand and same node deduplicate")
        require(len(attached) == c + 2, "append keeps prior expressions")
        require(attached[c][5:7] == [0x400, "0x400: fixture write"] and attached[-1][5:7] == [0x500, "0x500: second write"], "metadata stamped at attachment time")
        require(one("first-still-owned")[1] is (a == 1), "register replacement/concretization/removal ownership")
        require(one("physical")[1] == 0x5a, "sequence physical value")
    return checks
