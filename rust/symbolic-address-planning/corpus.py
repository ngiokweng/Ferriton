"""Bounded ARM effective-address and symbolic memory-instruction workloads."""

ARCHITECTURES = ("arm32", "aarch64")
BASE = 0x1000


def op(operation, **fields):
    return {"op": operation, **fields}


def workloads():
    for arch in ARCHITECTURES:
        base, index, dst, size = (("r1", "r2", "r0", 4) if arch == "arm32"
                                  else ("x1", "x2", "x0", 8))
        store_value = "0x44332211" if arch == "arm32" else "0x8877665544332211"
        def case(name, *ops):
            return {"name": name, "arch": arch, "ops": list(ops)}

        yield case("lea-base-index-concrete",
                   op("write_reg", name=base, value="0x1000"),
                   op("write_reg", name=index, value="0x20"),
                   op("new_mem", key="m", addr="0", size=size, base=base,
                      index=index, scale="3", displacement="0x10"),
                   op("init_lea", memory="m"), op("memory_state", memory="m"))

        yield case("lea-symbolic-index-and-live-variable",
                   op("write_reg", name=base, value="0x1000"),
                   op("write_reg", name=index, value="0x20"),
                   op("symbolize_reg", name=base, as_="base_var"),
                   op("symbolize_reg", name=index, as_="index_var"),
                   op("new_mem", key="m", addr="0", size=size, base=base,
                      index=index, scale="3", displacement="0x10"),
                   op("init_lea", memory="m"), op("memory_state", memory="m"),
                   op("set_var", var="index_var", value="0x21"),
                   op("memory_state", memory="m"), op("init_lea", memory="m"),
                   op("memory_state", memory="m"))

        yield case("array-load-from-symbolic-effective-address",
                   op("write_reg", name=base, value="0x1000"),
                   op("write_reg", name=index, value="0x20"),
                   op("symbolize_reg", name=base, as_="base_var"),
                   op("symbolize_reg", name=index, as_="index_var"),
                   op("mode", name="MEMORY_ARRAY", enable=True),
                   op("mode", name="SYMBOLIZE_LOAD", enable=True),
                   op("write_area", addr="0x1100", data="1122334455667788"),
                   op("process", code=("020191e7" if arch == "arm32" else "207862f8"),
                      address="0x2000"), op("snapshot"))

        yield case("array-store-from-symbolic-effective-address",
                   op("write_reg", name=base, value="0x1000"),
                   op("write_reg", name=index, value="0x20"),
                   op("write_reg", name=dst, value=store_value),
                   op("symbolize_reg", name=base, as_="base_var"),
                   op("symbolize_reg", name=index, as_="index_var"),
                   op("mode", name="MEMORY_ARRAY", enable=True),
                   op("mode", name="SYMBOLIZE_STORE", enable=True),
                   op("process", code=("020181e7" if arch == "arm32" else "207822f8"),
                      address="0x2000"), op("snapshot"))

        yield case("concrete-index-only-symbolized-filter",
                   op("mode", name="ONLY_ON_SYMBOLIZED", enable=True),
                   op("write_reg", name=base, value="0x1000"),
                   op("write_reg", name=index, value="0x20"),
                   op("process", code=("020191e7" if arch == "arm32" else "207862f8"),
                      address="0x2000"), op("snapshot"),
                   op("symbolize_reg", name=base, as_="base_var"),
                   op("process", code=("020191e7" if arch == "arm32" else "207862f8"),
                      address="0x2004"), op("snapshot"))

        yield case("symbolic-base-load-default-memory-model",
                   op("write_reg", name=base, value="0x1000"),
                   op("symbolize_reg", name=base, as_="base_var"),
                   op("write_area", addr="0x1000", data="1122334455667788"),
                   op("process", code=("000091e5" if arch == "arm32" else "200040f9"),
                      address="0x2000"), op("snapshot"))

        yield case("post-index-writeback",
                   op("write_reg", name=base, value="0x1000"),
                   op("write_area", addr="0x1000", data="1122334455667788"),
                   op("process", code=("040091e4" if arch == "arm32" else "208440f8"),
                      address="0x2000"), op("read_reg", name=base), op("snapshot"))

        yield case("extended-or-negative-index",
                   op("write_reg", name=base, value="0x1000"),
                   op("write_reg", name=index, value="0x4"),
                   op("process", code=("020111e7" if arch == "arm32" else "20c862f8"),
                      address="0x2000"), op("snapshot"))

        yield case("malformed-effective-addresses",
                   op("new_mem", key="zero", addr="0", size=0),
                   op("new_mem", key="unaligned", addr="0", size=3),
                   op("new_mem", key="valid", addr="0", size=size,
                      base="not_a_register"),
                   op("process", code="00", address="0x2000"))


def implementation_workloads():
    """Cases for the proposed LEA plus symbolic-array-read unit only."""
    for arch in ARCHITECTURES:
        base, index, size = (("r1", "r2", 4) if arch == "arm32"
                             else ("x1", "x2", 8))

        def case(name, *ops):
            return {"name": name, "arch": arch, "ops": list(ops)}

        yield case("lea-concrete-base-index",
                   op("write_reg", name=base, value="0x1000"),
                   op("write_reg", name=index, value="0x20"),
                   op("new_mem", key="m", addr="0", size=size, base=base,
                      index=index, scale="3", displacement="0x10"),
                   op("init_lea", memory="m"), op("memory_state", memory="m"))

        yield case("lea-symbolic-registers-are-live",
                   op("write_reg", name=base, value="0x1000"),
                   op("write_reg", name=index, value="0x20"),
                   op("symbolize_reg", name=base, as_="base_var"),
                   op("symbolize_reg", name=index, as_="index_var"),
                   op("new_mem", key="m", addr="0", size=size, base=base,
                      index=index, scale="3", displacement="0x10"),
                   op("init_lea", memory="m"), op("memory_state", memory="m"),
                   op("set_var", var="index_var", value="0x21"),
                   op("memory_state", memory="m"))

        for symbolize_load in (True, False):
            ops = [
                op("write_reg", name=base, value="0x1000"),
                op("write_reg", name=index, value="0x20"),
                op("symbolize_reg", name=base, as_="base_var"),
                op("symbolize_reg", name=index, as_="index_var"),
                op("write_area", addr="0x1070", data="1122334455667788"),
                op("mode", name="MEMORY_ARRAY", enable=True),
                op("mode", name="SYMBOLIZE_LOAD", enable=symbolize_load),
                op("new_mem", key="m", addr="0", size=size, base=base,
                   index=index, scale="3", displacement="0x10"),
                op("init_lea", memory="m"),
                op("memory_ast", memory="m"),
            ]
            yield case("array-read-symbolic-index" if symbolize_load
                       else "array-read-collapsed-index", *ops)

