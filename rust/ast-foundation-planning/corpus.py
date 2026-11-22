"""Explicit original-only workloads for review before the Rust graph port."""


def op(action, **fields):
    return {"op": action, **fields}


class Case:
    def __init__(self, name, area):
        self.name, self.area = name, area
        self.ops = [op("context", key="c")]

    def add(self, action, **fields):
        self.ops.append(op(action, **fields))
        return self

    def node(self, key, kind="bv", **fields):
        return self.add("node", key=key, ctx=fields.pop("ctx", "c"), kind=kind, **fields)

    def bv(self, key, value, size=8):
        return self.node(key, value=hex(value), size=size)

    def variable(self, key="v", size=8, id=0, alias="", ctx="c"):
        self.add("variable", key="s"+key, type=2, origin=0, id=id, size=size, alias=alias, comment="")
        return self.node(key, "variable", var="s"+key, ctx=ctx)

    def binary(self, key, kind, left, right, ctx="c"):
        return self.node(key, kind, left=left, right=right, ctx=ctx)

    def expression(self, key="e", node="v", id=0, type=2, comment=""):
        return self.add("expression", key=key, node=node, id=id, type=type, comment=comment)

    def state(self, *keys, render=True):
        for key in keys:
            self.add("node_state", node=key, render=render)
        return self

    def result(self):
        return {"name": self.name, "area": self.area, "request": {"ops": self.ops}}


def workloads():
    for width in range(1, 513):
        c = Case(f"width-{width}", "all-widths")
        c.node("i", "integer", value=hex((1 << 512)-1)).bv("a", (1 << 512)-1, width).bv("b", 1 << (width-1), width)
        c.variable(size=width, id=width*513).binary("sum", "add", "a", "b").binary("xor", "xor", "sum", "v")
        c.expression(node="xor", id=width).node("r", "reference", expr="e")
        c.add("variable_update", ctx="c", name=f"SymVar_{width*513}", value=hex((1 << 512)-1))
        c.add("representation", ctx="c", id=width % 3).state("i", "a", "sum", "xor", "v", "r")
        yield c.result()
    for value in (0, 1, 2, (1 << 64), (1 << 511), (1 << 512)-1):
        c = Case(f"integer-{value.bit_length()}-{value & 3}", "integer")
        c.node("i", "integer", value=hex(value)).state("i").add("integer_value", node="i")
        yield c.result()
    for optimized in (False, True):
        for folded in (False, True):
            for kind in ("add", "xor"):
                for left, right in (("z", "a"), ("a", "z"), ("a", "a"), ("a", "b"), ("v", "v"), ("v", "w"), ("v", "z"), ("z", "v"), ("z16", "a"), ("a", "z16")):
                    c = Case(f"mode-{optimized}-{folded}-{kind}-{left}-{right}", "modes-and-identity")
                    c.add("mode", ctx="c", id=1, enabled=optimized).add("mode", ctx="c", id=3, enabled=folded)
                    c.bv("a", 7).bv("b", 7).bv("z", 0).bv("z16", 0, 16).variable().variable("w", id=1)
                    c.binary("r", kind, left, right)
                    # Width errors leave no result handle.
                    if left != "z16" and right != "z16" or optimized:
                        c.state("r").add("compare", left="r", right=left).add("compare", left="r", right=right)
                    yield c.result()
    for kind in ("add", "xor"):
        c = Case(f"post-error-{kind}", "error-state")
        c.bv("a", 1).bv("b", 2).bv("wide", 3, 16).binary("r", kind, "a", "b").state("r")
        c.add("set_child", node="r", index=7, child=None).add("set_child", node="r", index=0, child=None)
        c.add("set_child", node="r", index=0, child="wide").state("r", "a", "wide")
        c.add("set_child", node="r", index=0, child="a").state("r")
        c.add("resize_children", node="r", count=1).add("init", node="r", parents=False).state("r", render=False)
        c.add("add_child", node="r", child="b").add("init", node="r", parents=False).state("r")
        c.add("add_child", node="r", child="wide").add("init", node="r", parents=False).state("r", "wide", render=False)
        yield c.result()
    c = Case("bv-child-mutation-errors", "error-state").bv("a", 1).bv("b", 4)
    for key, value in (("zero", 0), ("large", 513), ("narrow", (1 << 32)+8), ("good", 8), ("payload", (1 << 512)-1)):
        c.node(key, "integer", value=hex(value))
    c.add("set_child", node="a", index=0, child="b").state("a", render=False)
    c.add("set_child", node="a", index=0, child="payload").state("a")
    for key in ("zero", "large", "narrow", "good"):
        c.add("set_child", node="a", index=1, child=key).state("a")
    c.add("integer_value", node="a").add("resize_children", node="a", count=1).add("init", node="a", parents=False).state("a", render=False)
    yield c.result()
    for width in (0, 513, 0xffffffff):
        c = Case(f"invalid-width-{width}", "constructor-errors")
        c.node("bad", "bv", value="0xffff", size=width)
        c.add("variable", key="bad", type=2, origin=0, id=0, size=width, alias="", comment="")
        yield c.result()
    for repeated in (0, 1, 3):
        c = Case(f"parent-counter-{repeated}", "parents-and-copy").variable().bv("one", 1).binary("p", "add", "v", "v")
        for _ in range(repeated):
            c.add("init", node="p", parents=False)
        c.add("init", node="v", parents=True)
        c.add("duplicate", key="copy", node="v").add("duplicate", key="p_copy", node="p")
        c.state("v", "p_copy").add("set_child", node="p", index=0, child="one").state("v")
        c.add("set_child", node="p", index=1, child="one").state("v")
        c.add("watch_node", key="p", node="p").add("drop_node", key="p").add("alive_node", key="p").state("v")
        yield c.result()
    c = Case("copied-inflated-parent-map", "parents-and-copy").bv("a", 1).bv("b", 2).binary("p", "add", "a", "b")
    c.add("init", node="p", parents=False).add("duplicate", key="copy", node="a").state("a", "copy")
    c.add("parent_remove", node="copy", parent="p").state("copy")
    c.add("parent_add", node="copy", parent="p").state("copy").add("drop_node", key="p").state("copy")
    yield c.result()
    c = Case("ordinary-sharing-and-comparison", "parents-and-copy").bv("a", 1).bv("b", 1)
    c.add("compare", left="a", right="b").binary("shared", "add", "a", "b").binary("root", "xor", "shared", "shared")
    c.add("duplicate", key="copy", node="root").add("child", key="left", node="copy", index=0).add("child", key="right", node="copy", index=1)
    c.add("compare", left="left", right="right").add("compare", left="left", right="shared")
    c.add("child", key="old_integer", node="a", index=0).add("duplicate", key="new_bv", node="a").add("child", key="new_integer", node="new_bv", index=0)
    c.add("compare", left="old_integer", right="new_integer").state("copy", "left", "right", "old_integer", "new_integer")
    yield c.result()
    c = Case("variable-collision-tombstone", "variable-pool").variable(alias="original")
    c.add("variable", key="collision", type=0, origin=123, id=0, size=8, alias="other", comment="other")
    c.node("same", "variable", var="collision").add("compare", left="v", right="same")
    c.add("variable_alias", var="collision", value="ignored").state("same")
    c.add("variable_alias", var="sv", value="別名\x00🙂").state("same")
    c.add("variable", key="wide", type=2, origin=0, id=0, size=16, alias="", comment="")
    c.node("bad", "variable", var="wide").add("variable_update", ctx="c", name="SymVar_0", value="0x12345")
    c.add("variable_value", ctx="c", name="SymVar_0").state("v")
    c.add("variable_init", ctx="c", name="SymVar_0", value="0x1", node="v")
    c.add("watch_node", key="v", node="v").add("drop_node", key="v").add("drop_node", key="same").add("alive_node", key="v")
    c.node("dead", "variable", var="sv")
    for name in ("SymVar_0", "missing"):
        c.add("variable_value", ctx="c", name=name).add("variable_node", ctx="c", name=name).add("variable_update", ctx="c", name=name, value="0xff")
    c.add("variable_init", ctx="c", name="null", value="0x1", node=None).add("variable_value", ctx="c", name="null")
    yield c.result()
    c = Case("variable-update-error-commits-value", "error-state").variable().bv("b", 2).bv("wide", 3, 16).binary("r", "add", "v", "b")
    c.add("set_child", node="r", index=1, child="wide").add("variable_update", ctx="c", name="SymVar_0", value="0x1234")
    c.add("variable_value", ctx="c", name="SymVar_0").state("v", "r").add("set_child", node="r", index=1, child="b").state("r")
    yield c.result()
    c = Case("diamond-copies-reference-caches", "expressions").variable().bv("one", 1).bv("two", 2)
    c.binary("old", "add", "v", "two").expression(node="old", comment="註解\x00🙂\nline")
    c.node("r", "reference", expr="e").binary("p", "xor", "r", "v").binary("diamond", "add", "p", "p")
    c.add("duplicate", key="dup_ref", node="r").add("duplicate", key="dup", node="diamond").add("unroll", key="unrolled", node="diamond")
    c.binary("inner", "add", "v", "one").binary("new", "add", "inner", "one")
    c.state("r", "dup_ref", "diamond").add("expression_ast", expr="e", node="new").state("r", "dup_ref", "old", "new", "diamond")
    c.add("variable_update", ctx="c", name="SymVar_0", value="0x7").state("r", "dup_ref", "diamond", "dup", "unrolled")
    c.add("expression_ast", expr="e", node="one").state("r", "dup_ref", "diamond", "dup", "unrolled")
    c.add("expression_new_ast", expr="e", key="new_ast").add("compare", left="new_ast", right="one")
    for mode in range(3):
        c.add("representation", ctx="c", id=mode).state("r").add("expression_state", expr="e")
    c.add("representation", ctx="c", id=3).state("r")
    yield c.result()
    c = Case("set-ast-width-error-and-recover", "error-state").bv("a", 1).bv("b", 2).bv("wide", 4, 16)
    c.expression(node="a").node("r", "reference", expr="e").binary("p", "add", "r", "b")
    c.add("expression_ast", expr="e", node="a").add("expression_ast", expr="e", node="wide").add("expression_state", expr="e").state("p", "r")
    c.add("expression_ast", expr="e", node="b").state("p", "r")
    yield c.result()
    c = Case("absent-expression-root", "expressions").expression(node=None)
    c.add("expression_state", expr="e").add("expression_new_ast", expr="e", key="bad").node("bad", "reference", expr="e")
    c.bv("good", 7).add("expression_ast", expr="e", node="good").add("expression_state", expr="e")
    yield c.result()
    c = Case("full-expression-origins-copy-and-assignment", "memory-and-expression").variable().bv("one", 1).binary("lea", "add", "v", "one")
    c.add("memory", key="m", address=(1 << 64)-8, size=8).add("memory_pc", memory="m", value=(1 << 64)-1).add("memory_lea", memory="m", node="lea")
    for i, slot in enumerate(("base", "index", "segment")):
        value = dict(id=288+i, parent=288+i, name="reg"+str(i), high=63, low=0, mutable=True, shift=1, shift_value=i+2, extend=1, extend_size=64, vas=1, vector_index=i, subtracted=True)
        c.add("memory_register", memory="m", slot=slot, value=value)
    for slot, value in (("scale", 4), ("displacement", (1 << 64)-1)):
        c.add("memory_immediate", memory="m", slot=slot, value=dict(value=value, size=8, shift=1, shift_value=2, subtracted=True))
    c.add("memory_copy", memory="m", key="copy").expression(node="lea", id=(1 << 64)-1, type=0, comment="comment\x00🙂\nnext")
    c.add("expression_memory", expr="e", memory="m").add("expression_register", expr="e", value=dict(id=288, parent=288, name="origin", high=63, low=0, mutable=True))
    c.add("expression_address", expr="e", value=123).add("expression_tainted", expr="e", value=True).add("expression_disassembly", expr="e", value="source\x00🙂")
    c.add("expression_copy", expr="e", key="copy").expression(key="destination", node="one", id=5)
    c.add("expression_disassembly", expr="destination", value="keep-destination").add("expression_assign", expr="destination", source="e")
    c.add("memory_address", memory="m", value=8).add("memory_lea", memory="m", node=None)
    c.add("memory_nested", memory="m", slot="base", mutation="bits", high=31, low=0)
    c.add("memory_nested", memory="m", slot="scale", mutation="value", value=2, size=1)
    c.add("variable_update", ctx="c", name="SymVar_0", value="0x7").add("memory_state", memory="m").add("memory_state", memory="copy")
    for mode in range(3):
        c.add("representation", ctx="c", id=mode)
        for typ in range(3):
            c.add("expression_type", expr="e", value=typ).add("expression_state", expr="e")
    c.add("expression_state", expr="copy").add("expression_state", expr="destination")
    c.add("expression_assign", expr="e", source="e").add("expression_comment", expr="e", value="").add("expression_state", expr="e")
    yield c.result()
    for size in (0, 1, 2, 3, 4, 8, 10, 16, 32, 64, 65, 0xffffffff):
        c = Case(f"memory-size-{size}", "memory-values").add("memory", key="m")
        c.add("memory_state", memory="m").add("memory", key="m", address=(1 << 64)-1, size=size).add("memory_state", memory="m")
        yield c.result()
    c = Case("memory-range-error-order-and-equality", "memory-values").bv("a", 1).bv("b", 2)
    c.add("memory", key="a").add("memory", key="b").add("memory_lea", memory="a", node="a").add("memory_lea", memory="b", node="b")
    c.add("memory_bits", memory="a", high=7, low=0).add("memory_bits", memory="b", high=8, low=1).add("memory_compare", left="a", right="b")
    for action, fields in (("memory_bits", {"high": 512, "low": 0}), ("memory_bits", {"high": 3, "low": 7}), ("memory_high", {"value": 513}), ("memory_high", {"value": 31}), ("memory_low", {"value": 512}), ("memory_bits", {"high": 63, "low": 0})):
        c.add(action, memory="a", **fields).add("memory_state", memory="a").add("memory_copy", memory="a", key="copy").add("memory_compare", left="a", right="copy")
    c.add("memory_assign", memory="b", source="a").add("memory_compare", left="a", right="b")
    yield c.result()
    c = Case("nested-memory-mutation", "memory-values").add("memory", key="m", address=0, size=8)
    for slot in ("base", "index", "segment", "scale", "displacement"):
        c.add("memory_nested", memory="m", slot=slot, mutation="bits", high=7, low=0)
        c.add("memory_nested", memory="m", slot=slot, mutation="high", value=15)
        c.add("memory_nested", memory="m", slot=slot, mutation="low", value=8)
        c.add("memory_nested", memory="m", slot=slot, mutation="properties", value=dict(shift=6, shift_register=288, subtracted=True))
    c.add("memory_state", memory="m")
    yield c.result()
    for address in (0, 0x1000, (1 << 64)-8, (1 << 64)-1):
        for offset in (0, 1, 7, 8, 9):
            c = Case(f"memory-overlap-{address}-{offset}", "memory-values")
            c.add("memory", key="a", address=address, size=8).add("memory", key="b", address=(address+offset) % (1 << 64), size=1)
            c.add("memory_compare", left="a", right="b")
            yield c.result()
    c = Case("mixed-contexts-assignment-and-retention", "contexts").variable()
    c.add("context", key="d").add("representation", ctx="d", id=1).variable("w", id=0, ctx="d")
    c.binary("mixed", "add", "v", "w", ctx="d").state("mixed")
    c.add("variable_update", ctx="d", name="SymVar_0", value="0x7").state("mixed")
    c.add("variable_update", ctx="c", name="SymVar_0", value="0x9").state("mixed")
    c.add("context", key="copy").add("context_assign", ctx="copy", source="c").add("variable_node", ctx="copy", name="SymVar_0")
    c.add("variable_update", ctx="copy", name="SymVar_0", value="0x55").state("v", "mixed").add("variable_value", ctx="copy", name="SymVar_0").add("variable_value", ctx="c", name="SymVar_0")
    c.add("mode", ctx="copy", id=1, enabled=True).bv("zero", 0).binary("optimized", "add", "v", "zero").add("compare", left="v", right="optimized")
    c.add("context", key="shared_modes", share_modes="c").binary("also_optimized", "add", "v", "zero", ctx="shared_modes").add("compare", left="v", right="also_optimized")
    c.add("garbage", ctx="copy")
    c.add("watch_context", key="c", ctx="c").add("drop_context", key="c").state("v", "mixed").add("alive_context", key="c")
    yield c.result()
    c = Case("native-liveness-with-origins", "lifetime").variable().bv("one", 1).binary("lea", "add", "v", "one")
    c.expression(node="one").add("memory", key="m").add("memory_lea", memory="m", node="lea").add("expression_memory", expr="e", memory="m")
    c.add("watch_node", key="v", node="v").add("watch_context", key="ctx", ctx="c")
    c.add("drop_variable", key="sv").add("drop_node", key="v").add("drop_node", key="lea").add("drop_node", key="one")
    c.add("drop_memory", key="m").add("drop_context", key="c").add("alive_node", key="v").add("alive_context", key="ctx")
    c.add("drop_expression", key="e").add("alive_node", key="v").add("alive_context", key="ctx")
    yield c.result()
    c = Case("cross-context-folding-and-expression-replacement", "contexts").bv("a", 1).bv("b", 2)
    c.add("context", key="d").add("representation", ctx="d", id=1)
    c.binary("normal", "add", "a", "b", ctx="d").state("normal")
    c.add("mode", ctx="d", id=3, enabled=True).binary("folded", "add", "a", "b", ctx="d").state("folded")
    c.expression(node="a").node("r", "reference", expr="e").add("expression_ast", expr="e", node="folded").state("r")
    yield c.result()
    for depth in (511, 512, 513):
        c = Case(f"hash-depth-{depth}", "hash-depth").variable().bv("one", 1).add("alias", key="r", node="v")
        for _ in range(depth-2):
            c.binary("r", "add", "r", "one")
        c.state("r", render=False).add("duplicate", key="copy", node="r").state("copy", render=False)
        yield c.result()
    c = Case("reference-chain-search-extraction", "traversal").variable().expression()
    c.node("r", "reference", expr="e").expression(key="e2", node="r", id=0).node("rr", "reference", expr="e2")
    c.add("dereference", key="v2", node="rr").add("compare", left="v", right="v2")
    for unroll in (False, True):
        for reverse in (False, True):
            c.add("extract", node="rr", unroll=unroll, reverse=reverse)
    for kind in (0, 191, 241, 229):
        # ANY, INTEGER, VARIABLE, REFERENCE (verified enum values in source).
        c.add("search", node="rr", type=kind)
    yield c.result()
