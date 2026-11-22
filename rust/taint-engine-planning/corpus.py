"""Select ARM cases that distinguish the native taint rules."""

from itertools import product

ARCHITECTURES = ("arm32", "aarch64")
OPERATIONS = ("assign", "union")
PAIRS = ("mem-imm", "mem-mem", "mem-reg", "reg-imm", "reg-mem", "reg-reg")


def propagation(arch, operation, pair, seeds=0, pointer="off", layout="disjoint",
                graph="none", wrapped=False):
    return dict(arch=arch, kind="propagation", operation=operation, pair=pair, seeds=seeds,
                pointer=pointer, layout=layout, graph=graph, wrapped=wrapped)


def workloads():
    for arch in ARCHITECTURES:
        yield dict(arch=arch, kind="storage")
        for field, empty in product(("base", "index", "segment"), (False, True)):
            yield dict(arch=arch, kind="pointer", field=field, empty=empty)
        for target, flag, graph in product(("memory", "register"), (False, True),
                                           ("bitvector", "aligned", "array")):
            yield dict(arch=arch, kind="direct", target=target, flag=flag, graph=graph)
        for operation, pair, seeds in product(OPERATIONS, PAIRS, range(4)):
            yield propagation(arch, operation, pair, seeds)
        for operation, pair in product(OPERATIONS, PAIRS):
            yield propagation(arch, operation, pair, 3, wrapped=True)
        for operation, pair, seeds, graph in product(OPERATIONS, PAIRS, (0, 3),
                                                    ("bitvector", "aligned", "array")):
            yield propagation(arch, operation, pair, seeds, graph=graph, wrapped=True)
        for operation, pointer, seeds in product(OPERATIONS, ("enabled", "source", "destination", "both"), (0, 1)):
            for pair in ("mem-mem", "reg-mem"):
                yield propagation(arch, operation, pair, seeds, pointer, graph="bitvector", wrapped=True)
        for pair, pointer in product(("mem-imm", "mem-reg"), ("off", "destination")):
            yield propagation(arch, "union", pair, 2, pointer, graph="aligned", wrapped=True)
        for operation, layout, seeds in product(OPERATIONS,
                                                ("narrow-source", "narrow-destination", "forward", "backward",
                                                 "wrapped-address", "empty-source", "empty-destination"), (1, 2)):
            yield propagation(arch, operation, "mem-mem", seeds, layout=layout, graph="array", wrapped=True)
        for operation, layout in product(OPERATIONS, ("forward", "empty-source", "empty-destination")):
            yield propagation(arch, operation, "mem-mem", 1, "enabled", layout, graph="aligned")


def invalid_requests(compact):
    good = propagation("arm32", "assign", "mem-mem")
    yield from ("", "null", "[]", "{}", '{"arch":')
    for key, wrong in (("arch", "x86"), ("arch", []), ("kind", "other"), ("operation", 0),
                       ("pair", "imm-imm"), ("seeds", -1), ("seeds", 4), ("seeds", True),
                       ("seeds", 0.0), ("pointer", "on"), ("layout", "empty"), ("graph", None),
                       ("wrapped", 0), ("extra", 1)):
        yield compact({**good, key: wrong})
    yield compact(dict(arch="arm32", kind="pointer", field="base", empty=1))
    yield compact(dict(arch="arm32", kind="pointer", field="invalid", empty=False))
