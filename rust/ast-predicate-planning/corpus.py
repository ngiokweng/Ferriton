"""Original-only workloads; expected values always come from pinned Triton."""
import importlib.util
from itertools import product
from pathlib import Path

path = Path(__file__).resolve().parents[1] / "ast-foundation-planning/corpus.py"
spec = importlib.util.spec_from_file_location("_predicate_case_builder", path)
base = importlib.util.module_from_spec(spec)
spec.loader.exec_module(base)
Case = base.Case
COMPARISONS = ("sge", "sgt", "sle", "slt", "uge", "ugt", "ule", "ult", "equal", "distinct")
NARY = ("land", "lor", "lxor")
KINDS = (*COMPARISONS, "iff", "ite", *NARY, "lnot")
ARITY = {kind: 3 if kind == "ite" else 1 if kind == "lnot" else 2 for kind in KINDS}


def printers(c, *keys):
    for mode in range(3):
        c.add("representation", ctx="c", id=mode).state(*keys)
    return c


def setup(c, width=8):
    c.bv("a", 1, width).bv("b", 0, width).bv("wide", 1, width+1)
    c.bv("onebit", 1, 1).variable(size=width)
    c.binary("t", "equal", "a", "a").binary("f", "distinct", "a", "a")
    c.binary("p", "equal", "v", "a")
    return c


def predicate(c, key, kind, node="a", logical="t", ctx="c"):
    if kind in COMPARISONS:
        return c.binary(key, kind, node, "b", ctx=ctx)
    if kind == "iff" or kind in NARY:
        return c.binary(key, kind, logical, "f", ctx=ctx)
    if kind == "lnot":
        return c.node(key, kind, node=logical, ctx=ctx)
    return c.node(key, kind, **{"if": logical, "then": node, "else": "b", "ctx": ctx})


def workloads():
    for width in range(1, 513):
        c = Case(f"compare-width-{width}", "all-widths-signed-boundaries-and-printers")
        for key, value in (("zero", 0), ("one", 1), ("sign", 1 << (width-1)),
                           ("positive", (1 << (width-1))-1), ("max", (1 << width)-1)):
            c.bv(key, value, width)
        c.variable(size=width, id=width)
        keys = []
        for kind in COMPARISONS:
            for index, (left, right) in enumerate((("zero", "zero"), ("max", "one"), ("sign", "positive"), ("positive", "sign"), ("v", "sign"))):
                key = kind+str(index)
                c.binary(key, kind, left, right)
                keys.append(key)
        printers(c, *keys)
        c.add("variable_update", ctx="c", name=f"SymVar_{width}", value=hex((1 << width)-1))
        c.state(*(kind+"4" for kind in COMPARISONS))
        # The same branch widths must survive an actual ITE and live updates.
        c.node("choice", "ite", **{"if": "equal4", "then": "v", "else": "one"})
        printers(c, "choice")
        yield c.result()

    for width in range(1, 5):
        for left, right in product(range(1 << width), repeat=2):
            c = Case(f"small-{width}-{left}-{right}", "exhaustive-small-comparisons")
            c.bv("a", left, width).bv("b", right, width)
            for kind in COMPARISONS:
                c.binary(kind, kind, "a", "b")
            printers(c, *COMPARISONS)
            yield c.result()

    for count in range(2, 6):
        for values in product((False, True), repeat=count):
            c = setup(Case(f"truth-{count}-{''.join(str(int(v)) for v in values)}", "nary-truth-tables-and-overloads"))
            parts = ["t" if v else "f" for v in values]
            keys = []
            for kind in NARY:
                for as_list in (False, True):
                    key = kind+str(as_list)
                    c.node(key, kind, children=parts, list=as_list)
                    keys.append(key)
                if count == 2:
                    c.binary(kind, kind, *parts)
                    keys.append(kind)
            if count == 2:
                c.binary("iff", "iff", *parts).node("lnot", "lnot", node=parts[0])
                keys += ["iff", "lnot"]
            printers(c, *keys)
            yield c.result()

    for optimized, folded in product((False, True), repeat=2):
        for kind in KINDS:
            c = setup(Case(f"factory-modes-{kind}-{optimized}-{folded}", "factory-modes-contexts-and-identity"))
            c.add("context", key="other").add("representation", ctx="other", id=1)
            for ctx in ("c", "other"):
                c.add("mode", ctx=ctx, id=1, enabled=optimized).add("mode", ctx=ctx, id=3, enabled=folded)
            predicate(c, "r", kind, ctx="other")
            predicate(c, "s", kind, node="v", logical="p", ctx="other")
            c.state("r", "s").add("compare", left="r", right="a")
            if kind in NARY:
                for count in (0, 1, 2, 3):
                    for as_list in (False, True):
                        c.node("collection", kind, ctx="other", children=["t"]*count, list=as_list)
                        if count >= 2:
                            c.state("collection")
            c.add("variable_update", ctx="c", name="SymVar_0", value="0x1").state("s")
            c.add("watch_context", key="old", ctx="c").add("drop_context", key="c")
            c.state("r", "s").add("alive_context", key="old")
            yield c.result()

        for condition in ("t", "f", "a", "b", "onebit", "p"):
            for then, otherwise in (("a", "wide"), ("t", "onebit"), ("onebit", "t"), ("a", "v"), ("t", "p")):
                c = setup(Case(f"ite-bypass-{optimized}-{folded}-{condition}-{then}-{otherwise}", "ite-mode-validation-precedence"))
                c.add("mode", ctx="c", id=1, enabled=optimized).add("mode", ctx="c", id=3, enabled=folded)
                c.node("r", "ite", **{"if": condition, "then": then, "else": otherwise})
                # Observe the handle only when native factory validation can succeed.
                bypass = (optimized or folded) and condition != "p"
                valid = condition in ("t", "f", "p") and (then, otherwise) in (("a", "v"), ("t", "p"))
                if bypass or valid:
                    printers(c, "r")
                    c.add("compare", left="r", right=then).add("compare", left="r", right=otherwise)
                    c.add("variable_update", ctx="c", name="SymVar_0", value="0x1").state("r")
                yield c.result()

    for kind in KINDS:
        c = setup(Case(f"mutation-{kind}", "mutation-errors-extra-children-and-recovery"))
        predicate(c, "r", kind)
        c.state("r").add("set_child", node="r", index=99, child=None).add("set_child", node="r", index=0, child=None)
        if kind in COMPARISONS:
            c.add("set_child", node="r", index=0, child="wide").state("r")
            c.add("set_child", node="r", index=0, child="a").state("r")
        elif kind == "iff":
            for index, child in ((0, "onebit"), (1, "a"), (0, "t"), (1, "f")):
                c.add("set_child", node="r", index=index, child=child).state("r")
        elif kind == "ite":
            for index, child in ((0, "a"), (1, "wide"), (0, "t"), (1, "a"), (1, "onebit"), (2, "t"), (1, "p"), (2, "f")):
                c.add("set_child", node="r", index=index, child=child).state("r")
        else:
            c.add("set_child", node="r", index=0, child="onebit").state("r")
            c.add("set_child", node="r", index=0, child="t").state("r")
        count = ARITY[kind]
        c.add("child", key="last", node="r", index=count-1)
        c.add("resize_children", node="r", count=count-1).add("init", node="r", parents=False).state("r", render=False)
        c.add("add_child", node="r", child="last").add("init", node="r", parents=False).state("r")
        # Extra logical children participate in hash/parents; ITE symbolization differs.
        c.add("add_child", node="r", child="p").add("init", node="r", parents=False).state("r", "p")
        c.add("add_child", node="r", child="v").add("init", node="r", parents=False).state("r")
        c.add("resize_children", node="r", count=count+1).add("init", node="r", parents=False)
        c.add("variable_update", ctx="c", name="SymVar_0", value="0x1").state("r")
        c.binary("ancestor", "equal", "r", "r")
        c.add("init", node="r", parents=True).state("r", "ancestor")
        c.add("duplicate", key="copy", node="r").state("copy")
        yield c.result()

        c = setup(Case(f"reference-{kind}", "references-parents-copy-unroll-and-mutation"))
        predicate(c, "r", kind, node="v", logical="p")
        c.expression(node="r").node("ref", "reference", expr="e")
        c.add("duplicate", key="copy", node="ref").add("unroll", key="unrolled", node="ref")
        c.add("variable_update", ctx="c", name="SymVar_0", value="0xff")
        printers(c, "r", "ref", "copy", "unrolled")
        c.add("expression_ast", expr="e", node="t").state("ref", "copy", "unrolled")
        c.node("not_ref", "lnot", node="ref").state("not_ref")
        c.add("expression_ast", expr="e", node="onebit").state("ref", "not_ref")
        c.add("expression_ast", expr="e", node="f").state("ref", "not_ref")
        c.add("extract", node="unrolled", unroll=True, reverse=False)
        yield c.result()

    for kind in COMPARISONS:
        c = setup(Case(f"constructor-errors-{kind}", "constructor-errors"))
        c.binary("bad", kind, "a", "wide").binary("reverse", kind, "wide", "a")
        # Logical 1-bit and scalar 1-bit values may be compared without a type check.
        c.binary("mixed", kind, "t", "onebit")
        printers(c, "mixed")
        yield c.result()

    c = setup(Case("logical-constructor-errors", "constructor-errors"))
    c.binary("bad", "iff", "a", "b").binary("bad2", "iff", "t", "a")
    c.node("bad3", "lnot", node="a")
    for kind in NARY:
        for parts in ([], ["t"], ["t", "a"], ["f", "t", "a"], ["t", "a", "p"]):
            for as_list in (False, True):
                c.node("bad", kind, children=parts, list=as_list)
    yield c.result()

    for folded in (False, True):
        c = setup(Case(f"raw-caches-{folded}", "unmasked-caches-and-printers"))
        c.bv("big", 0x100, 16).binary("raw", "or", "a", "big")
        c.add("mode", ctx="c", id=3, enabled=folded)
        for kind in COMPARISONS:
            c.binary(kind, kind, "raw", "a")
        c.node("ite", "ite", **{"if": "p", "then": "raw", "else": "a"})
        printers(c, "raw", "ite", *COMPARISONS)
        c.add("variable_update", ctx="c", name="SymVar_0", value="0x1")
        printers(c, "ite")
        yield c.result()

    for width in (1, 2, 8, 31, 64, 255, 256, 511):
        for high in sorted({width, min(width+1, 511), 511}):
            for sign_set in (False, True):
                c = Case(f"raw-high-{width}-{high}-{sign_set}", "unmasked-caches-and-printers")
                c.bv("a", (1 << (width-1)) if sign_set else 0, width).bv("big", 1 << high, 512)
                c.binary("raw", "or", "a", "big").variable(size=width)
                c.binary("condition", "equal", "v", "a")
                c.expression(node="raw").node("ref", "reference", expr="e")
                c.node("choice", "ite", **{"if": "condition", "then": "ref", "else": "a"})
                keys = []
                for kind in COMPARISONS:
                    for prefix, left, right in (("", "raw", "a"), ("r_", "a", "ref")):
                        key = prefix+kind
                        c.binary(key, kind, left, right)
                        keys.append(key)
                printers(c, "raw", "ref", "choice", *keys)
                yield c.result()

    for own_optimized, own_folded, receiving_optimized, receiving_folded in product((False, True), repeat=4):
        for condition in ("a", "b", "t", "f", "p"):
            label = f"ite-receiver-{own_optimized}-{own_folded}-{receiving_optimized}-{receiving_folded}-{condition}"
            c = setup(Case(label, "ite-mode-validation-precedence"))
            c.add("context", key="other").add("representation", ctx="other", id=1)
            for ctx, optimized, folded in (("c", own_optimized, own_folded), ("other", receiving_optimized, receiving_folded)):
                c.add("mode", ctx=ctx, id=1, enabled=optimized).add("mode", ctx=ctx, id=3, enabled=folded)
            c.node("r", "ite", ctx="other", **{"if": condition, "then": "a", "else": "wide"})
            if (receiving_optimized or receiving_folded) and condition != "p":
                c.state("r").add("compare", left="r", right="a").add("compare", left="r", right="wide")
            yield c.result()

    for condition in ("t", "f", "p"):
        for then, otherwise in (("a", "v"), ("v", "a"), ("v", "v"), ("t", "p"), ("p", "f")):
            c = setup(Case(f"ite-live-{condition}-{then}-{otherwise}", "ite-selection-symbolization-and-ancestors"))
            c.expression("condition_expr", condition).node("cond_ref", "reference", expr="condition_expr")
            c.node("choice", "ite", **{"if": "cond_ref", "then": then, "else": otherwise})
            # Ordinary scalar factories may fold an ITE with an unselected variable.
            if then in ("a", "v"):
                c.add("mode", ctx="c", id=3, enabled=True)
                c.binary("ancestor", "add", "choice", "a")
                c.add("mode", ctx="c", id=3, enabled=False)
            for replacement in ("f", "t", "p"):
                c.add("expression_ast", expr="condition_expr", node=replacement)
                printers(c, "cond_ref", "choice")
                if then in ("a", "v"):
                    c.state("ancestor")
                c.add("variable_update", ctx="c", name="SymVar_0", value="0x1").state("choice")
                c.add("variable_update", ctx="c", name="SymVar_0", value="0x0").state("choice")
            # An extra deep symbolic child changes depth/hash/parents but never
            # the ITE's selected-branch symbolization or its printed prefix.
            c.add("expression_ast", expr="condition_expr", node="t")
            c.add("add_child", node="choice", child="p").add("init", node="choice", parents=False)
            printers(c, "choice")
            yield c.result()

    c = setup(Case("reference-logical-cache-suppression", "references-parents-copy-unroll-and-mutation"))
    c.expression(node="t").node("ref", "reference", expr="e")
    c.expression("outer", "ref", id=1).node("ref2", "reference", expr="outer")
    # Independent true root: do not inherit a replacement's own parent edge.
    c.binary("equivalent", "iff", "f", "f").state("ref", "ref2")
    for replacement in ("equivalent", "onebit", "t", "f", "p"):
        c.add("expression_ast", expr="e", node=replacement).state("ref", "ref2")
    yield c.result()

    c = setup(Case("reference-logical-error-recovery", "references-parents-copy-unroll-and-mutation"))
    c.expression(node="t").node("ref", "reference", expr="e").node("not_ref", "lnot", node="ref")
    c.binary("equivalent", "iff", "f", "f").state("ref", "not_ref")
    # Keep one ancestor path through the failing LNOT. With a sibling reference,
    # its update before the throw depends on native parent pointer order.
    for replacement in ("equivalent", "onebit", "t", "f", "p"):
        c.add("expression_ast", expr="e", node=replacement).state("ref", "not_ref")
    yield c.result()

    for optimized, folded in product((False, True), repeat=2):
        c = setup(Case(f"symbolic-identities-{optimized}-{folded}", "symbolic-repeated-operands"))
        c.add("mode", ctx="c", id=1, enabled=optimized).add("mode", ctx="c", id=3, enabled=folded)
        keys = []
        for kind in COMPARISONS:
            c.binary(kind, kind, "v", "v")
            keys.append(kind)
        for kind in ("iff", *NARY):
            c.binary(kind, kind, "p", "p")
            keys.append(kind)
        c.node("not", "lnot", node="p").node("not_not", "lnot", node="not")
        c.node("same_choice", "ite", **{"if": "p", "then": "v", "else": "v"})
        keys += ["not", "not_not", "same_choice"]
        printers(c, *keys)
        c.add("compare", left="same_choice", right="v").add("compare", left="not_not", right="p")
        c.add("variable_update", ctx="c", name="SymVar_0", value="0x1").state(*keys)
        yield c.result()

    for kind in (*NARY, "lnot"):
        c = setup(Case(f"partial-error-copy-{kind}", "mutation-errors-extra-children-and-recovery"))
        predicate(c, "r", kind, logical="p")
        c.add("add_child", node="r", child="onebit").add("init", node="r", parents=False)
        c.state("r")
        c.add("duplicate", key="bad_copy", node="r")
        c.add("unroll", key="bad_unroll", node="r")
        # Native newInstance rewires copied edges without initialization;
        # retain the partial evaluation, old hash and installed bad child.
        c.state("r", "bad_copy", "bad_unroll")
        c.add("resize_children", node="r", count=ARITY[kind]).add("init", node="r", parents=True)
        c.state("r")
        yield c.result()

    for kind in KINDS:
        for target in (511, 512, 513):
            c = setup(Case(f"depth-{kind}-{target}", "hash-depth-boundaries"))
            if kind in COMPARISONS:
                for i in range(target-3):
                    c.binary("chain"+str(i), "add", "a" if i == 0 else "chain"+str(i-1), "b")
                predicate(c, "r", kind, node="chain"+str(target-4))
            else:
                # A comparison starts at depth 3; LNOT raises it one per step.
                for i in range(target-4):
                    c.node("chain"+str(i), "lnot", node="t" if i == 0 else "chain"+str(i-1))
                predicate(c, "r", kind, logical="chain"+str(target-5))
            c.state("r", render=False).add("duplicate", key="copy", node="r").state("copy", render=False)
            yield c.result()
