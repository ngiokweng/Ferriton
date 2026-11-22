"""Synthetic memory workloads shared by planning and rust-anything recording."""

import random

ARCHITECTURES = ("arm32", "aarch64")
SIZES = (1, 2, 4, 8, 10, 16, 32, 64)
MAX_ADDR = (1 << 64) - 1
BASE = 0x1003


def op(operation, **fields):
    return {"op": operation, **fields}


def mem(name, addr, size, **fields):
    return op(name, addr=addr, size=size, **fields)


def mode(name, enable=True):
    return op("mode", name=name, enable=enable)


def named(name, **fields):
    return {"as": name, **fields}


def workloads():
    for arch in ARCHITECTURES:
        def case(name, *ops):
            return {"name": name, "arch": arch, "ops": list(ops)}

        b = BASE
        yield case("mixed-and-kept-ast",
                   mem("memory_ast", b, 4), mem("defined", b, 4),
                   op("write_area", addr=b, data="11223344"),
                   mem("symbolize", b + 1, 2, **named("v", alias="memory_值")),
                   mem("memory_ast", b, 4, **named("read")), op("map"),
                   mem("clear_concrete", b + 1, 2), mem("read", b, 4),
                   mem("value", b, 4), op("set_variable", var="v", value=0xDCBA),
                   mem("read_area", b, 4), mem("value", b, 4),
                   op("saved_ast", node="read"),
                   op("write_byte", addr=b + 2, value=0x56),
                   mem("symbolized", b, 4), mem("value", b, 4),
                   op("concretize_byte", addr=b + 1), mem("value", b, 4),
                   op("saved_ast", node="read"), op("map"),
                   op("concretize_all"), op("expression_ids"))

        yield case("assignment-and-retained-byte",
                   op("new_expr", value=0x1234, width=16, **named("source")),
                   mem("assign", b, 2, expr="source"), op("expr", expr="source"),
                   mem("read_area", b, 2), mem("symbolized", b, 2),
                   op("cell", addr=b, **named("byte")), op("map"),
                   op("replace_expr_ast", expr="source", value=0x7788, width=16),
                   mem("value", b, 2),
                   op("replace_expr_ast", expr="byte", value=0xAA, width=8),
                   op("value_byte", addr=b), mem("read", b, 2),
                   op("write_area", addr=b, data="99"),
                   mem("memory_ast", b, 2), op("expr", expr="byte"),
                   op("concretize_all"), op("expression_ids"))

        yield case("assignment-from-symbolic-read",
                   mode("ALIGNED_MEMORY"), mode("ONLY_ON_SYMBOLIZED"),
                   mem("write", b, 2, value=0x0201),
                   mem("symbolize", b, 2, **named("v")),
                   mem("memory_ast", b + 1, 1, **named("from")),
                   op("new_expr", node="from", **named("source")),
                   mem("assign", b + 8, 1, expr="source"),
                   mem("read", b + 8, 1), mem("symbolized", b + 8, 1),
                   op("set_variable", var="v", value=0xABCD),
                   mem("value", b + 8, 1), mem("read", b + 8, 1),
                   mem("concretize", b, 2), mem("value", b + 8, 1),
                   op("map"))

        for source in ("assign", "symbolize"):
            for aligned in (False, True):
                for size in SIZES:
                    value = int.from_bytes(bytes(range(1, size + 1)), "little")
                    start = [
                        mode("ALIGNED_MEMORY", aligned),
                        mem("write", b, size, value=value),
                    ]
                    if source == "assign":
                        start += [op("new_expr", value=value, width=size * 8, **named("e")),
                                  mem("assign", b, size, expr="e")]
                    else:
                        start += [mem("symbolize", b, size, **named("v")),
                                  op("set_variable", var="v", value=value ^ 0xFF)]
                    yield case(f"{source}-{size}-aligned-{aligned}", *start,
                               mem("memory_ast", b, size), mem("read_area", b, size),
                               mem("symbolized", b, size), op("map"),
                               op("cell", addr=b, **named("held")),
                               op("cell", addr=b + size - 1),
                               mem("concretize", b, size), op("map"),
                               mem("memory_ast", b, size), op("expr", expr="held"),
                               op("expression_ids"))

        yield case("aligned-source-replacement-and-overlap",
                   mode("ALIGNED_MEMORY"),
                   op("new_expr", value=0x12345678, width=32, **named("source")),
                   mem("assign", b, 4, expr="source"),
                   mem("memory_ast", b, 4),
                   op("replace_expr_ast", expr="source", value=0xABCDEF00, width=32),
                   mem("value", b, 4), mem("value", b, 2), mem("read", b, 4),
                   mode("ALIGNED_MEMORY", False), mem("value", b, 4),
                   mode("ALIGNED_MEMORY"), mem("value", b, 4),
                   op("write_byte", addr=b + 2, value=0x55), mem("value", b, 4),
                   mem("memory_ast", b, 4), op("map"))

        yield case("only-symbolized-and-cache-mode-changes",
                   mode("ALIGNED_MEMORY"), mode("ONLY_ON_SYMBOLIZED"),
                   op("new_expr", value=65535, width=16, **named("source")),
                   mem("assign", b, 2, expr="source"),
                   mem("memory_ast", b, 2), mem("symbolized", b, 2), op("map"),
                   mem("symbolize", b, 2, **named("v")), mem("memory_ast", b, 2),
                   mode("ALIGNED_MEMORY", False),
                   mem("assign", b, 2, expr="source"), mem("memory_ast", b, 2),
                   mode("ALIGNED_MEMORY"), mem("memory_ast", b, 2),
                   op("concretize_all"), mem("memory_ast", b, 2))

        yield case("wrapped-addresses-and-cache",
                   mode("ALIGNED_MEMORY"),
                   mem("write", MAX_ADDR - 1, 4, value=0x11223344),
                   mem("symbolize", MAX_ADDR - 1, 4, **named("v")),
                   op("map"), mem("read_area", MAX_ADDR - 1, 4),
                   mem("value", MAX_ADDR - 1, 4), mem("symbolized", 0, 1),
                   op("write_byte", addr=0, value=0x99),
                   mem("memory_ast", MAX_ADDR - 1, 4),
                   mem("concretize", MAX_ADDR, 2), op("map"),
                   mem("read_area", MAX_ADDR - 1, 4))

        yield case("width-errors-preserve-state",
                   op("new_expr", value=0x42, width=8, **named("source")),
                   mem("assign", b, 2, expr="source"), op("map"),
                   mem("symbolize", b, 1, **named("v")),
                   op("set_variable", var="v", value=256), mem("read", b, 1),
                   mem("value", b, 1), op("map"),
                   mem("write", b, 1, value=256), op("map"),
                   mem("memory_ast", b, 0), mem("memory_ast", b, 3),
                   op("set_variable", var="v", value=255), mem("value", b, 1),
                   op("expression_ids"))

        for start in (BASE, MAX_ADDR - 4):
            for old_size in SIZES:
                for offset in sorted({-1, 0, old_size // 2, old_size}):
                    overlap_addr = (start + offset) & MAX_ADDR
                    yield case(f"overlap-{start}-{old_size}-{offset}",
                               mode("ALIGNED_MEMORY"),
                               mem("symbolize", start, old_size, **named("old")),
                               mem("memory_ast", start, old_size),
                               mem("symbolize", overlap_addr, 2, **named("new")),
                               op("set_variable", var="new", value=0xBCDA),
                               mem("memory_ast", start, old_size),
                               mem("concretize", overlap_addr, 2),
                               mem("memory_ast", start, old_size),
                               mem("symbolized", start, old_size))

        rng = random.Random(67238)
        for index in range(12):
            writes = []
            for _ in range(8):
                address = b + rng.randrange(24)
                size = rng.choice(SIZES[:5])
                writes.append(mem("write", address, size, value=rng.getrandbits(size * 8)))
            yield case(f"sparse-mixed-{index}",
                       mode("AST_OPTIMIZATIONS", bool(index % 2)),
                       mode("ALIGNED_MEMORY", bool(index % 3)),
                       *writes, mem("symbolize", b + 2, 4, **named("v")),
                       mem("symbolize", b + 4, 2, **named("w")),
                       op("set_variable", var="v", value=0x01020304),
                       mem("read_area", b, 32), mem("memory_ast", b, 32),
                       mem("clear_concrete", b + 4, 4), mem("memory_ast", b, 32),
                       op("write_area", addr=b, data="004455"),
                       mem("memory_ast", b, 32), op("map"))
