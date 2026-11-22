"""Original-only graph workloads for the proposed scalar operator extension."""
import importlib.util
from pathlib import Path

_path = Path(__file__).resolve().parents[1] / "ast-foundation-planning/corpus.py"
_spec = importlib.util.spec_from_file_location("retained_foundation_corpus", _path)
_foundation = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_foundation)
Case = _foundation.Case
BINARY = ("and", "ashr", "lshr", "mul", "nand", "nor", "or", "sdiv", "shl",
          "smod", "srem", "sub", "udiv", "urem", "xnor")
UNARY = ("neg", "not")
KINDS = (*BINARY, *UNARY)


def operation(case, key, kind, left="a", right="b", ctx="c"):
    if kind in UNARY:
        return case.node(key, kind, node=left, ctx=ctx)
    return case.binary(key, kind, left, right, ctx=ctx)


def workloads():
    for width in range(1, 513):
        c = Case(f"all-operators-width-{width}", "all-widths-and-printers")
        c.bv("a", 1 << (width-1), width).bv("b", (1 << width)-1, width)
        c.variable(size=width, id=width, alias="輸入_λ")
        for kind in KINDS:
            operation(c, kind, kind)
        for representation in range(3):
            c.add("representation", ctx="c", id=representation).state(*KINDS)
        # Each new node also receives a genuine variable-update propagation.
        for kind in KINDS:
            operation(c, "s_"+kind, kind, "v", "b")
        c.add("variable_update", ctx="c", name=f"SymVar_{width}", value=hex((1 << 512)-1))
        c.state(*("s_"+kind for kind in KINDS))
        yield c.result()

    pairs = (("z", "a"), ("a", "z"), ("a", "a"), ("a", "b"), ("v", "v"),
             ("v", "w"), ("v", "z"), ("z", "v"), ("a", "one"), ("one", "a"),
             ("a", "max"), ("max", "a"), ("z16", "a"), ("a", "z16"),
             ("a", "one16"), ("max16", "a"), ("wide", "a"), ("a", "wide"))
    for optimized in (False, True):
        for folded in (False, True):
            for kind in KINDS:
                for left, right in (pairs if kind in BINARY else ((x, "a") for x in ("a", "z", "max", "v", "wide"))):
                    c = Case(f"modes-{optimized}-{folded}-{kind}-{left}-{right}", "modes-and-identity")
                    c.add("mode", ctx="c", id=1, enabled=optimized).add("mode", ctx="c", id=3, enabled=folded)
                    for key, value, width in (("a", 7, 8), ("b", 7, 8), ("z", 0, 8), ("one", 1, 8),
                                              ("max", 255, 8), ("z16", 0, 16), ("one16", 1, 16),
                                              ("max16", 65535, 16), ("wide", 256, 16)):
                        c.bv(key, value, width)
                    c.variable().variable("w", id=1)
                    # A failed construction leaves this previous handle installed.
                    c.bv("r", 99)
                    operation(c, "r", kind, left, right)
                    c.state("r", left, right).add("compare", left="r", right=left).add("compare", left="r", right=right)
                    yield c.result()

    for width in (1, 2, 7, 8, 31, 32, 33, 63, 64, 65, 127, 128, 255, 256, 511, 512):
        maximum, sign = (1 << width)-1, 1 << (width-1)
        pairs = ((0, 0), (maximum, 0), (sign, maximum), (sign, sign), (maximum, 2),
                 (1, maximum), (sign-1, maximum), (maximum, sign-1))
        for kind in BINARY:
            c = Case(f"numeric-traps-{width}-{kind}", "signed-zero-and-overflow")
            for index, (left, right) in enumerate(pairs):
                c.bv("a", left, width).bv("b", right, width)
                operation(c, "r", kind).state("r")
            yield c.result()
        for kind in ("ashr", "lshr", "shl"):
            for optimized in (False, True):
                c = Case(f"shift-traps-{width}-{kind}-{optimized}", "shift-narrowing-and-modes")
                c.add("mode", ctx="c", id=1, enabled=optimized).bv("a", sign+1, width)
                for count in (0, 1, width-1, width, width+1, 511, 512, (1 << 32), (1 << 32)+1, maximum):
                    c.bv("b", count, width)
                    operation(c, "r", kind).state("r")
                yield c.result()

    for kind in KINDS:
        arity = 1 if kind in UNARY else 2
        c = Case(f"mutations-{kind}", "mutation-errors-extra-children-and-recovery")
        c.bv("a", 5).bv("b", 3).bv("wide", 256, 16).variable()
        operation(c, "r", kind)
        c.state("r").add("set_child", node="r", index=7, child=None).add("set_child", node="r", index=0, child=None)
        c.add("set_child", node="r", index=0, child="wide").state("r", "a", "wide")
        c.add("set_child", node="r", index=0, child="a").state("r")
        if arity == 2:
            c.add("set_child", node="r", index=1, child="wide").state("r")
            c.add("set_child", node="r", index=1, child="b").state("r")
        c.add("resize_children", node="r", count=arity-1).add("init", node="r", parents=False).state("r", render=False)
        c.add("add_child", node="r", child="a" if arity == 1 else "b").add("init", node="r", parents=False).state("r")
        c.add("add_child", node="r", child="v").add("init", node="r", parents=False).state("r", "v")
        c.add("add_child", node="r", child="wide").add("init", node="r", parents=False).state("r", "wide")
        c.add("variable_update", ctx="c", name="SymVar_0", value="0x7f").state("r")
        c.add("duplicate", key="copy", node="r").state("copy")
        yield c.result()

        c = Case(f"reference-sharing-{kind}", "references-parents-and-copies").variable().bv("b", 3)
        operation(c, "r", kind, "v", "v")
        c.expression(node="r").node("ref", "reference", expr="e")
        c.binary("parent", "add", "ref", "ref").add("duplicate", key="copy", node="parent")
        c.add("unroll", key="unrolled", node="parent").add("init", node="r", parents=False)
        c.add("variable_update", ctx="c", name="SymVar_0", value="0xfd")
        c.state("r", "ref", "parent", "copy", "unrolled", "v")
        c.add("expression_ast", expr="e", node="b").state("ref", "parent", "copy", "unrolled")
        yield c.result()

        for optimized in (False, True):
            for folded in (False, True):
                c = Case(f"mixed-context-{kind}-{optimized}-{folded}", "mixed-context-ownership").add("context", key="other")
                c.bv("a", 7).node("b", "bv", value="0x0", size=8, ctx="other")
                c.add("representation", ctx="other", id=1)
                c.add("mode", ctx="other", id=1, enabled=optimized).add("mode", ctx="other", id=3, enabled=folded)
                operation(c, "r", kind, ctx="other")
                c.add("watch_context", key="c", ctx="c").add("drop_context", key="c").state("r")
                c.add("alive_context", key="c").add("drop_node", key="a").add("drop_node", key="r").add("alive_context", key="c")
                yield c.result()

    # Preserve the OR quirk in downstream numeric operations and folding too.
    for optimized in (False, True):
        for folded in (False, True):
            c = Case(f"or-unmasked-descendants-{optimized}-{folded}", "unmasked-or-descendants")
            c.add("mode", ctx="c", id=1, enabled=optimized).add("mode", ctx="c", id=3, enabled=folded)
            c.bv("a", 1).bv("wide", 256, 16).binary("leak", "or", "a", "wide").bv("b", 2).bv("z", 0)
            keys = ["leak"]
            for kind in KINDS:
                pairs = (("leak", "b"), ("b", "leak"), ("leak", "z"), ("z", "leak"), ("leak", "leak")) if kind in BINARY else (("leak", "b"),)
                for index, (left, right) in enumerate(pairs):
                    key = kind+str(index)
                    operation(c, key, kind, left, right)
                    keys.append(key)
            for representation in range(3):
                c.add("representation", ctx="c", id=representation).state(*keys)
            yield c.result()

    for kind in KINDS:
        for level in (511, 512, 513):
            c = Case(f"hash-level-{kind}-{level}", "hash-level-boundaries").bv("b", 1).variable()
            current = "v"
            for index in range(level-1):
                key = f"n{index}"
                operation(c, key, kind, current, "b")
                current = key
            c.state(current, render=False).add("duplicate", key="copy", node=current).state("copy", render=False)
            yield c.result()
