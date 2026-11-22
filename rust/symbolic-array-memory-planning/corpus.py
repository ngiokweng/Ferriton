"""Fixed-address array-memory workloads; original operations supply every result."""

ARCHITECTURES = ("arm32", "aarch64")
SIZES = (1, 2, 4, 8, 10, 16, 32, 64)
MAX_ADDR = (1 << 64) - 1
BASE = 0x1003


def op(operation, **fields):
    return {"op": operation, **fields}


def mem(name, addr=BASE, size=1, **fields):
    return op(name, addr=addr, size=size, **fields)


def mode(name="MEMORY_ARRAY", enable=True):
    return op("mode", name=name, enable=enable)


def workloads():
    for arch in ARCHITECTURES:
        def case(name, *ops, area="state"):
            return {"name": name, "arch": arch, "area": area, "ops": list(ops)}

        yield case("lazy-array-and-concrete-before-mode",
                   mem("write", size=2, value=0x2211), op("expression_ids"), mode(),
                   op("expression_ids"), mem("memory_ast", size=2, **{"as": "old"}),
                   op("expression_ids"), mem("read", size=2), op("map"),
                   mem("concretize", size=2), mem("memory_ast", size=2),
                   op("saved_ast", node="old"), op("expression_ids"),
                   op("concretize_all"), mem("value", size=2), op("expression_ids"),
                   op("saved_ast", node="old"), area="lazy-and-retained")

        for size in SIZES:
            value = int.from_bytes(bytes(range(1, size + 1)), "little")
            for source in ("write", "symbolize", "assign"):
                for optimized in (False, True):
                    start = [mode(), mode("AST_OPTIMIZATIONS", optimized),
                             mode("ALIGNED_MEMORY"), mode("SYMBOLIZE_LOAD"), mode("SYMBOLIZE_STORE")]
                    if source == "write":
                        start += [mem("write", size=size, value=value)]
                    elif source == "symbolize":
                        start += [mem("write", size=size, value=value),
                                  mem("symbolize", size=size, **{"as": "v", "alias": "array_記憶體"})]
                    else:
                        start += [op("new_expr", value=value, width=size * 8, **{"as": "e"}),
                                  mem("assign", size=size, expr="e")]
                    yield case(f"{source}-{size}-optimized-{optimized}", *start,
                               mem("memory_ast", size=size, **{"as": "held"}),
                               mem("read_area", size=size), mem("value", size=size),
                               mem("symbolized", size=size), op("map"), op("expression_ids"),
                               mem("concretize", size=size), op("map"),
                               mem("memory_ast", size=size), op("saved_ast", node="held"),
                               op("concretize_all"), mem("memory_ast", size=size),
                               op("expression_ids"), area="all-widths")

        yield case("symbolic-overwrite-and-kept-read",
                   mode(), mem("write", size=2, value=0x1234),
                   mem("symbolize", size=2, **{"as": "v"}),
                   mem("memory_ast", size=2, **{"as": "before"}),
                   op("set_variable", var="v", value=0xABCD),
                   mem("value", size=2), mem("read", size=2),
                   op("saved_ast", node="before"), mem("concretize"),
                   op("set_variable", var="v", value=0x5566),
                   mem("value", size=2), mem("read", size=2),
                   op("saved_ast", node="before"), op("map"),
                   mem("write", addr=BASE + 1, value=0x99), mem("value", size=2),
                   op("saved_ast", node="before"), area="variable-and-snapshot")

        yield case("concrete-clear-is-not-concretize",
                   mode(), mem("write", size=2, value=0x1234),
                   mem("symbolize", size=2, **{"as": "v"}), mem("clear_concrete", size=2),
                   mem("defined", size=2), mem("read", size=2), mem("value", size=2),
                   mem("concretize"), mem("value", size=2), op("map"),
                   mem("symbolized", size=2), area="concretization")

        yield case("array-source-snapshot-assignment",
                   mode(), mem("symbolize", size=2, **{"as": "v"}),
                   mem("memory_ast", size=2, **{"as": "load"}),
                   op("new_expr", node="load", **{"as": "source"}),
                   mem("assign", addr=BASE + 8, size=2, expr="source"),
                   op("set_variable", var="v", value=0xABCD),
                   mem("value", addr=BASE + 8, size=2), mem("read", addr=BASE + 8, size=2),
                   op("replace_expr_ast", expr="source", value=0x9988, width=16),
                   mem("value", addr=BASE + 8, size=2), op("map"), area="assignment")

        yield case("disjoint-symbolic-store-ancestry",
                   mode(), mem("symbolize", **{"as": "v"}),
                   mem("write", addr=BASE + 16, value=0x55),
                   mem("symbolized", addr=BASE + 16),
                   mem("symbolize", addr=BASE + 8, **{"as": "w"}),
                   mem("symbolized", addr=BASE + 8), op("concretize_byte", addr=BASE),
                   mem("symbolized"), mem("symbolized", addr=BASE + 8),
                   mem("memory_ast", addr=BASE + 16), op("map"),
                   op("set_variable", var="v", value=0xAA),
                   mem("value"), mem("value", addr=BASE + 16),
                   mem("read"), op("expression_ids"), area="array-ancestry")

        for start in (BASE, MAX_ADDR - 3):
            for offset in (-1, 0, 1, 3, 4):
                address = (start + offset) & MAX_ADDR
                yield case(f"overlap-{start}-{offset}", mode(),
                           mem("write", addr=start, size=4, value=0x11223344),
                           mem("symbolize", addr=start, size=4, **{"as": "old"}),
                           mem("memory_ast", addr=start, size=4, **{"as": "before"}),
                           mem("symbolize", addr=address, size=2, **{"as": "new"}),
                           op("set_variable", var="new", value=0xABCD),
                           mem("memory_ast", addr=start, size=4),
                           op("saved_ast", node="before"),
                           mem("concretize", addr=address, size=2),
                           op("set_variable", var="old", value=0x55667788),
                           mem("memory_ast", addr=start, size=4), op("map"),
                           area="overlap")

        yield case("long-store-history", mode(),
                   *(mem("write", addr=BASE + i % 7, value=i) for i in range(128)),
                   mem("memory_ast", size=8), op("expression_ids"), op("map"),
                   op("concretize_all"), mem("memory_ast", size=8),
                   area="history")

        yield case("old-aligned-cache-survives-array-write",
                   mode("ALIGNED_MEMORY"),
                   op("new_expr", value=0x1234, width=16, **{"as": "source"}),
                   mem("assign", size=2, expr="source"), mem("value", size=2), mode(),
                   mem("write", size=2, value=0x9988), mem("value", size=2), op("map"),
                   mode(enable=False), mem("value", size=2),
                   mode("ALIGNED_MEMORY", False), mem("value", size=2),
                   mem("concretize", size=2), mode("ALIGNED_MEMORY"),
                   mem("value", size=2), mode(), mem("value", size=2), area="mode-transitions")

        for only_symbolized in (False, True):
            yield case(f"bitvector-array-bitvector-{only_symbolized}",
                       mode("ONLY_ON_SYMBOLIZED", only_symbolized), mode("ALIGNED_MEMORY"),
                       mem("symbolize", size=2, **{"as": "old"}),
                       op("set_variable", var="old", value=0x1234), mode(),
                       mem("value", size=2), mem("symbolized", size=2),
                       mem("symbolize", addr=BASE + 1, **{"as": "new"}),
                       op("set_variable", var="new", value=0xAB),
                       mem("value", size=2), op("map"), mode(enable=False),
                       mem("memory_ast"), mem("memory_ast", addr=BASE + 1),
                       mode("ALIGNED_MEMORY", False), mem("memory_ast", size=2),
                       op("concretize_all"), mem("value", size=2), mode(),
                       mem("value", size=2), area="mode-transitions")

        for load in (False, True):
            yield case(f"numeric-load-index-shape-{load}",
                       mode(), mode("SYMBOLIZE_LOAD", load),
                       mem("write", size=2, value=0x1234), mem("memory_ast", size=2),
                       mode("AST_OPTIMIZATIONS"), mem("memory_ast", size=2),
                       area="load-index")

        for addr in (0, (1 << 32) - 1, 1 << 32, (1 << 32) + BASE, MAX_ADDR - 1):
            low = addr & 0xFFFFFFFF
            yield case(f"address-width-{addr}", mode(),
                       mem("write", addr=addr, size=4, value=0x12345678),
                       mem("memory_ast", addr=addr, size=4), mem("read_area", addr=addr, size=4),
                       mem("value", addr=low, size=4), mem("read", addr=low, size=4),
                       mem("symbolize", addr=addr, size=4, **{"as": "v"}),
                       op("set_variable", var="v", value=0xAABBCCDD),
                       mem("value", addr=addr, size=4), mem("value", addr=low, size=4),
                       op("map"), mem("concretize", addr=addr, size=4),
                       mem("value", addr=low, size=4), area="address-width")

        for printer in ("SMT", "PYTHON", "PCODE"):
            yield case(f"printer-{printer}", mode(),
                       mem("symbolize", size=2, **{"as": "v"}),
                       op("representation", name=printer), mem("memory_ast", size=2),
                       op("cell", addr=BASE), op("representation", name="SMT"),
                       mem("memory_ast", size=2), area="printers")

        for optimized in (False, True):
            yield case(f"errors-and-post-state-{optimized}", mode(),
                       mode("AST_OPTIMIZATIONS", optimized),
                       op("new_expr", value=0x44, width=8, **{"as": "e"}),
                       mem("assign", size=2, expr="e"), op("expression_ids"), op("map"),
                       mem("symbolize", **{"as": "v"}),
                       op("set_variable", var="v", value=256), mem("value"),
                       mem("write", value=256), op("map"), mem("value"),
                       mem("memory_ast", size=0), mem("memory_ast", size=3),
                       op("cell", addr=BASE, **{"as": "array"}),
                       mem("assign", size=1, expr="array"), op("expression_ids"),
                       op("new_expr", value=0, width=0, **{"as": "bad"}),
                       op("new_expr", value=0, width=513, **{"as": "bad"}),
                       mem("value"), op("map"), area="errors")
