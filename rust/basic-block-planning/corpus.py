"""Generate BasicBlock fixtures and validate source-derived container transitions."""

from copy import deepcopy
import itertools
import json

ADDRESSES = (0x1000, 0, 2**64 - 2, 2**32 - 1, 2**32, 2**64 - 1)
SIZES = (0, 1, 2, 4, 16, 17, 2**32 - 1)
ARCHES = ("arm32", "thumb", "aarch64")
MASK = 2**64 - 1


def canonical(value):
    """Return a stable UTF-8 JSON request representation."""
    return json.dumps(value, ensure_ascii=False, sort_keys=True, separators=(",", ":"))


def workloads():
    """Yield unique fixtures covering every operation against every address and size."""
    requests = set()
    for arch, construction in itertools.product(ARCHES, range(2)):
        combinations = {(address, size, 0) for address in range(6) for size in range(7)}
        for operation in range(1, 13):
            combinations.update(((size + operation) % 6, size, operation) for size in range(7))
            combinations.update((address, (address + operation) % 7, operation) for address in range(6))
        for address, size, operation in sorted(combinations):
            request = dict(arch=arch, address=address, size=size, construction=construction, operation=operation)
            text = canonical(request)
            assert text not in requests
            requests.add(text)
            yield request


def invalid_requests():
    """Yield malformed, mistyped and out-of-domain fixture requests."""
    yield from ("", "null", "[]", "true", "1", '"text"', "{", '["x"]', "NaN", "Infinity")
    base = dict(arch="arm32", address=0, size=0, construction=0, operation=0)
    for key in base:
        yield canonical({name: value for name, value in base.items() if name != key})
        for value in (None, True, False, "0", [], {}, -1, 0.0, 999999999999999999999):
            yield canonical(base | {key: value})
    for key, value in (("arch", "unconfigured"), ("arch", "ARM32"), ("arch", "😀"),
                       ("address", 6), ("size", 7), ("construction", 2), ("operation", 13), ("extra", 0)):
        yield canonical(base | {key: value})


def validate(request, observed):
    """Validate all transition rows against seed snapshots; return the assertion count.

    The independent model covers container sequencing, arithmetic, value isolation,
    shared expression identity and initialized Thumb. Seed operand/effect metadata
    is retained native regression data, not independently reimplemented here.
    """
    checks = 0

    def check(condition, context):
        nonlocal checks
        assert condition, context
        checks += 1

    check(isinstance(observed, list), "observer result")
    check(len(observed) >= 3, "source rows")
    sources = []
    start = ADDRESSES[request["address"]]
    for i, offset in enumerate((0, 0x123, 0x21)):
        row = observed[i]
        check(row[:2] == ["source", i], ("source row", i))
        value = row[2]
        address, size = (start + offset) & MASK, SIZES[(request["size"] + i) % 7]
        check(value["address"] == str(address), "seed address")
        check(value["size"] == size, "seed size")
        check(value["next"] == str((address + size) & MASK), "seed next")
        check(value["text"] == ("seed-0", "種子", "seed-2")[i], "seed text")
        check(value["printed"] == f'0x{address:x}: {value["text"]}', "seed printing")
        check(value["buffer"] == list(range(0xa0, 0xb0)), "physical opcode tail")
        check(value["thread"] == 37 and value["type"] == 123 and value["architecture"] == 1, "seed scalars")
        check(value["cpu_thumb"] == (request["arch"] == "thumb") and value["pc"] == "16384", "CPU unchanged")
        check("thumb" not in value, "never query copied native Thumb")
        check(value["expressions"][0][:5] == [True, True, 0, 0, "keep"], "anchored expression")
        sources.append(deepcopy(value))

    step, expected = 3, deepcopy(observed[:3])

    def relabel(value, address=None, size=None, text=None):
        if address is not None:
            value["address"] = str(address & MASK)
        if size is not None:
            value["size"] = size
        if text is not None:
            value["text"] = text
        value["next"] = str((int(value["address"]) + value["size"]) & MASK)
        value["printed"] = f'0x{int(value["address"]):x}: {value["text"] or "<not disassembled>"}'

    def add(target, source):
        value = deepcopy(source)
        if target:
            relabel(value, int(target[-1]["next"]))
        target.append(value)

    def show(tag, values):
        nonlocal step
        first = values[0]["address"] if values else "BasicBlock::getFirstAddress(): No instruction in the block."
        last = values[-1]["address"] if values else "BasicBlock::getLastAddress(): No instruction in the block."
        text = "\n".join(value["printed"] for value in values)
        expected.append(["block", step, tag, len(values), first, last, text, text])
        expected.extend(["item", step, deepcopy(value)] for value in values)
        step += 1

    def thumbs(tag, values):
        expected.extend(["thumb", step, tag, i, value] for i, value in enumerate(values))

    def remove(target, position):
        success = position < len(target)
        expected.append(["remove", step, position, success])
        if success:
            del target[position]

    def edit(target):
        value = target[0]
        relabel(value, start + 0x55, 3, "edited")
        operand = value["operands"][0]
        operand[5] = "0x9:8 bv[7..0]"
        operand[6][0], operand[6][-1] = "9", operand[5]

    block = []
    if request["construction"] == 0:
        block = deepcopy(sources)
    else:
        for source in sources:
            add(block, source)
    show("base", block)
    operation = request["operation"]
    if operation == 0:
        show("empty", [])
    elif operation == 1:
        for position in (1, 2**32 - 1, 0, 0, 0):
            remove(block, position)
            show("removed", block)
    elif operation in (2, 3):
        copied = deepcopy(block)
        if operation == 3:
            thumbs("assignment-before", [False, True, False, True])
            thumbs("assignment-after", [False, True, False])
            show("assigned", copied)
        edit(block)
        show("edited", block)
        show("copied" if operation == 2 else "independent", copied)
    elif operation == 4:
        edit(block)
        show("edited", block)
        del block[0]
        show("erased", block)
        block.insert(0, deepcopy(sources[2]))
        show("inserted", block)
        show("cleared", [])
    elif operation == 5:
        add(block, block[0])
        show("alias-front", block)
        add(block, block[-1])
        show("alias-back", block)
    elif operation == 6:
        thumbs("self-before", [True, False, True])
        thumbs("self-after", [True, False, True])
        show("self-assigned", block)
        remove(block, 0)
        thumbs("erase-after", [True, False])
        show("removed", block)
    elif operation == 7:
        for value in block:
            value["expressions"][0][4] = "共有"
        show("shared-source", block)
        show("shared-copy", block)
    elif operation == 8:
        default = deepcopy(sources[0])
        for key in ("address", "next"):
            default[key] = "0"
        for key in ("architecture", "thread", "type", "prefix", "condition", "size"):
            default[key] = 0
        for key in ("branch", "control", "taken", "tainted", "writeback", "update", "symbolized"):
            default[key] = False
        default["text"], default["printed"], default["buffer"] = "", "0x0: <not disassembled>", [0] * 16
        for key in ("operands", "loads", "stores", "reads", "writes", "immediates", "undefined", "expressions"):
            default[key] = []
        values = [default]
        show("default", values)
        thumbs("default", [False])
        add(values, sources[0])
        show("after-default", values)
    elif operation in (9, 10, 11):
        count = {9: 3, 10: 2, 11: 1}[operation]
        thumbs("assignment-before", [bool(i % 2) for i in range(count)])
        if operation != 11:
            thumbs("assignment-after", [bool(i % 2) for i in range(count)])
        show("assigned", block)
    elif operation == 12:
        values = [True, False, True]
        for position in (1, 1, 0):
            remove(block, position)
            values.pop()
            thumbs("erase-after", values)
            show("removed", block)
    check(len(observed) == len(expected), ("row count", len(observed), len(expected)))
    for index, (actual, wanted) in enumerate(zip(observed, expected)):
        check(actual == wanted, ("transition", index, actual, wanted))
    return checks
