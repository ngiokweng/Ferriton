"""Model custom native register placement, zero-width roots, taint and shared-owner witnesses."""

from itertools import product
import json

SHAPES = {"custom-register": (10, 2, 2), "volatile-node": (4, 2, 2), "callback-metadata": (4, 2, 2)}
SEED = 0x1122334455667788


def workloads():
    """Yield the supplemental scenarios independently of the frozen initial generator."""
    for arch in ("arm32", "aarch64"):
        for family, shape in SHAPES.items():
            for a, b, c in product(*(range(n) for n in shape)):
                yield dict(arch=arch, family=family, a=a, b=b, c=c)


def invalid_requests():
    """Return malformed bounds and types for each newly accepted request family."""
    for family, shape in SHAPES.items():
        for key, limit in zip(("a", "b", "c"), shape):
            for value in (-1, limit, True, 0.0, None, "0", [], {}):
                yield json.dumps(dict(arch="arm32", family=family, a=0, b=0, c=0) | {key: value})


def validate(request, rows):
    """Check source-derived supplemental invariants and return their assertion count."""
    checks = 0

    def require(condition, detail):
        nonlocal checks
        checks += 1
        assert condition, (request, detail, rows)

    def group(label):
        return [row for row in rows if row[0] == label]

    def one(label):
        found = group(label)
        require(len(found) == 1, (label, "one observation"))
        return found[0]

    require(not group("fixture-error"), "observer completed")
    state, attached, errors = one("state"), group("attached"), group("error")
    require(state[1:5] == [0, 0, 0, 0] and state[6] == len(attached), "effect boundaries and vector count")
    for index, row in enumerate(rows):
        if row[0] in ("result", "attached", "owned"):
            for rep in range(3):
                printed = rows[index + rep + 1]
                require(printed[:4] == ["print", row[0], row[1], rep] and isinstance(printed[4], str) and bool(printed[4]), "complete printer triplet")
    a, b, c = (request[key] for key in ("a", "b", "c"))
    family, arch = request["family"], request["arch"]
    parent_width = 64 if arch == "aarch64" else 32
    parent = "x0" if arch == "aarch64" else "r0"
    if family == "custom-register":
        high = (0, 23, 31, 31, 7, 23, 15, 31, 31, 31)[a]
        low = (0, 16, 24, 0, 0, 8, 0, 0, 0, 0)[a]
        require(one("custom") == ["custom", high - low + 1, low, high, a != 7], "public constructed register metadata")
        failed = a in (0, 3, 4)
        require(bool(errors) == failed and state[5] == int(not failed), "CPU ID flag classification precedes size switch")
        require(len(group("get-hook")) == int(a in (1, 2, 5, 6)), "only real byte/word insertion reads parent")
        if failed:
            message = "SymbolicEngine::insertSubRegisterInParent(): Invalid register size." if a == 0 else "SymbolicEngine::assignSymbolicExpressionToRegister(): The size of the symbolic expression is not equal to the target register."
            require(errors == [["error", message]], "exact custom-operand failure")
            require(one("next-id")[1] == (0 if a == 0 else 1), "failure ID consumption")
        else:
            value = SEED & ((1 << parent_width) - 1)
            if a in (1, 2):
                value = (value & ~0xff00) | (0x5a << 8)
            elif a in (5, 6):
                value = (value & ~0xffff) | 0x5a
            else:
                value = 0x5a
            result = one("result")
            require(result[2:4] == [1, parent] and result[7:10] == [value, parent_width, bool(c)], "native fixed byte/word placement and canonical parent")
            require(one("physical")[1] == value and one("owner")[1:] == [result[1], True], "canonical parent mutability controls ownership/write")
            require(one("written")[1] == "custom" and one("written")[5:7] == [high - low + 1, True], "original custom operand and input node recorded")
    elif family == "volatile-node":
        require(not errors and state[5] == 0 and len(attached) == 1, "zero-width root has one volatile attachment")
        require(one("result")[2:5] == [2, "unknown", "non-bitvector"] and one("result")[7:11] == [0, 0, False, False], "non-bitvector roots are accepted")
        require(one("returned-input")[1] is True and one("instruction-taint")[1] is bool(c), "root identity and independent instruction taint")
    else:
        require(not errors and state[5] == 1, "metadata callback succeeds")
        require(one("callback-taint")[1:] == [bool(c), False], "callback sees preexisting instruction taint and fresh expression")
        require(one("instruction-taint")[1] is (not bool(c) if a == 2 else bool(c)), "creation never recomputes instruction taint")
        require(one("physical")[1] == 0x5a, "metadata mutation preserves physical write")
        if a == 3:
            require([row[1] for row in attached] == [1, 0, 1], "nested vector keeps duplicate aliases")
            require(group("alias") == [["alias", 0, True, "after-alias", True], ["alias", 1, False, "metadata", False], ["alias", 2, True, "after-alias", True]], "all aliases observe returned owner's later mutation")
            require([row[4] for row in attached] == ["after-alias", "metadata", "after-alias"] and [row[10] for row in attached] == [True, False, True], "vector contains exact shared owners")
            require(one("owner")[1:] == [0, False], "returned nested expression differs from register owner")
        else:
            expected_metadata = [0x600, "0x600: callback metadata"] if a == 0 else [0x400, "0x400: fixture write"]
            require(one("result")[5:7] == expected_metadata, "instruction metadata read after callback")
            require(one("result")[10] is (a == 1) and one("owned")[10] is (a == 1) and attached[0][10] is (a == 1), "callback expression taint survives every alias")
    return checks
