"""Source-derived native workloads; no Rust-derived expected results."""
import importlib.util
from itertools import product
from pathlib import Path

path = Path(__file__).resolve().parents[1] / "ast-foundation-planning/corpus.py"
spec = importlib.util.spec_from_file_location("_statement_case_builder", path)
base = importlib.util.module_from_spec(spec)
spec.loader.exec_module(base)
Case = base.Case
KINDS = ("assert", "compound", "declare", "forall", "let", "string")
TYPES = dict(zip(KINDS, (3, 149, 157, 179, 199, 233)))
ARITY = dict(zip(KINDS, (1, 1, 1, 2, 3, 0)))


def printers(c, *keys):
    for mode in range(3):
        c.add("representation", ctx="c", id=mode).state(*keys)
    return c


def setup(c, width=8):
    c.bv("a", 1, width).bv("b", 0, width).variable(size=width)
    c.binary("t", "equal", "a", "a").binary("f", "distinct", "a", "a")
    c.binary("p", "equal", "v", "a").node("s", "string", value="alias")
    return c


def statement(c, key, kind, ctx="c", body="v"):
    if kind == "assert":
        return c.node(key, kind, node="p", ctx=ctx)
    if kind == "declare":
        return c.node(key, kind, node="v", ctx=ctx)
    if kind == "compound":
        return c.node(key, kind, children=["v", "p", "s"], ctx=ctx)
    if kind == "forall":
        return c.node(key, kind, children=["v"], body="p", ctx=ctx)
    if kind == "let":
        return c.node(key, kind, alias="alias", bound="v", body=body, ctx=ctx)
    return c.node(key, kind, value="alias", ctx=ctx)


def workloads():
    for width in range(1, 513):
        c = setup(Case(f"width-{width}", "all-widths-and-printers"), width)
        for kind in KINDS:
            statement(c, kind, kind)
        printers(c, *KINDS)
        c.add("variable_update", ctx="c", name="SymVar_0", value=hex((1 << width)-1))
        c.state(*KINDS).state("v", "p")
        yield c.result()

    texts = [chr(i) for i in range(128)]
    texts += ["", "alias", "a\x00b", "\x00tail", "head\x00", "a\nb\r\t\\\"'()", "é", "中", "繁體字", "🙂", "İıK", "e\u0301", "\u200c\u200d", "\U0010ffff"]
    texts += [char*n for n in (2, 511, 512, 513, 1024) for char in ("a", "é", "🙂")]
    for index, text in enumerate(texts):
        c = setup(Case(f"text-{index}", "utf8-nul-and-string-hashes"))
        c.node("text", "string", value=text).node("other", "string", value=text)
        c.add("string_value", node="text").add("compare", left="text", right="other")
        c.node("binding", "let", alias=text, bound="v", body="p")
        c.add("child", key="alias", node="binding", index=0).add("string_value", node="alias")
        printers(c, "text", "alias", "binding")
        c.add("duplicate", key="copy", node="text").add("unroll", key="plain", node="binding")
        c.state("copy", "plain").add("compare", left="text", right="copy")
        yield c.result()

    for optimized, folded in product((False, True), repeat=2):
        for kind in KINDS:
            c = setup(Case(f"context-modes-{kind}-{optimized}-{folded}", "receiver-context-modes-identity"))
            c.add("context", key="other").add("representation", ctx="other", id=1)
            c.add("mode", ctx="other", id=1, enabled=optimized).add("mode", ctx="other", id=3, enabled=folded)
            statement(c, "r", kind, ctx="other")
            statement(c, "again", kind, ctx="other")
            c.state("r", "again").add("compare", left="r", right="again")
            c.add("compare", left="r", right="v")
            if kind == "let":
                c.add("child", key="alias", node="r", index=0).state("alias")
            if kind == "assert":
                c.node("concrete", kind, node="t", ctx="other")
            elif kind == "compound":
                c.node("concrete", kind, children=["a", "s"], ctx="other")
            elif kind == "let":
                c.node("concrete", kind, alias="alias", bound="a", body="b", ctx="other")
            else:
                statement(c, "concrete", kind, ctx="other")
            c.state("concrete")
            c.add("variable_update", ctx="c", name="SymVar_0", value="0x3").state("r")
            yield c.result()

    for as_list in (False, True):
        for count in (0, 1, 2, 3, 8):
            c = setup(Case(f"collections-{as_list}-{count}", "vector-list-order-repeated-binders"))
            parts = (["v", "a", "s"]*3)[:count]
            c.node("block", "compound", children=parts, list=as_list)
            c.node("q", "forall", children=["v"]*count, body="p", list=as_list)
            if count:
                printers(c, "block", "q")
                c.add("compare", left="block", right=parts[0])
            yield c.result()

    for kind in KINDS:
        c = setup(Case(f"lifetime-copy-{kind}", "references-parents-copy-unroll-and-updates"))
        statement(c, "r", kind)
        c.expression(node="r").node("ref", "reference", expr="e")
        c.add("duplicate", key="copy", node="r").add("unroll", key="plain", node="ref")
        c.add("dereference", key="deref", node="ref")
        printers(c, "r", "ref", "copy", "plain")
        c.add("extract", node="ref", unroll=True, reverse=False)
        c.add("search", node="ref", type=TYPES[kind])
        c.add("variable_update", ctx="c", name="SymVar_0", value="0x3")
        c.state("r", "ref", "copy", "plain", "v")
        c.add("init", node="r", parents=True).state("r", "ref")
        c.add("watch_node", key="watch", node="r").add("drop_node", key="r")
        c.add("garbage", ctx="c").add("alive_node", key="watch")
        c.add("drop_expression", key="e").add("drop_node", key="ref").add("drop_node", key="deref")
        c.add("drop_node", key="copy").add("drop_node", key="plain")
        c.add("garbage", ctx="c").add("alive_node", key="watch")
        yield c.result()

    c = setup(Case("construct-errors", "constructor-errors"))
    for child in ("a", "s", "v"):
        c.node("bad", "assert", node=child)
        if child != "v":
            c.node("bad", "declare", node=child)
    c.expression(node="v").node("ref", "reference", expr="e")
    c.node("bad", "declare", node="ref")
    for children, body in (([], "t"), (["a"], "t"), (["ref"], "t"), (["v"], "a"), (["a"], "a")):
        c.node("bad", "forall", children=children, body=body)
    c.node("bad", "compound", children=[])
    yield c.result()

    for kind in KINDS:
        c = setup(Case(f"mutate-{kind}", "mutation-errors-extra-children-and-recovery"))
        statement(c, "r", kind)
        c.state("r")
        if ARITY[kind]:
            # Sort failures preserve the newly installed child and old caches.
            if kind in ("assert", "declare", "forall", "let"):
                original = {"assert": "p", "declare": "v", "forall": "v", "let": "s"}[kind]
                c.add("set_child", node="r", index=0, child="a").state("r", "a", render=False)
                if kind == "declare":
                    printers(c, "r")  # Native invalid-sort exceptions, not UB.
                c.add("duplicate", key="badcopy", node="r").state("badcopy", render=False)
                c.add("drop_node", key="badcopy")
                c.add("set_child", node="r", index=0, child=original).state("r")
            # Every source minimum-arity error, followed by repair/init.
            c.add("resize_children", node="r", count=0).add("init", node="r", parents=False).state("r", render=False)
            parts = {"assert": ["p"], "compound": ["v"], "declare": ["v"], "forall": ["v", "p"], "let": ["s", "v", "a"]}[kind]
            for part in parts:
                c.add("add_child", node="r", child=part)
            c.add("init", node="r", parents=False).state("r")
        # String init ignores all children, whereas structural kinds include them.
        c.add("add_child", node="r", child="v").add("init", node="r", parents=False)
        c.state("r", "v", render=kind != "forall")
        if kind == "forall":
            c.add("set_child", node="r", index=1, child="v")
            c.add("set_child", node="r", index=2, child="p").state("r")
        c.add("variable_update", ctx="c", name="SymVar_0", value="0x3").state("r", render=kind != "forall")
        c.add("duplicate", key="extra_copy", node="r").state("extra_copy", "v", render=False)
        yield c.result()

    c = setup(Case("forall-body-failure", "mutation-errors-extra-children-and-recovery"))
    statement(c, "r", "forall")
    c.add("set_child", node="r", index=1, child="a").state("r")
    c.add("set_child", node="r", index=1, child="p").state("r")
    yield c.result()

    for body in ("a", "t", "s", "v"):
        c = setup(Case(f"let-body-{body}", "let-metadata-logical-type-and-no-substitution"))
        c.node("r", "let", alias="SymVar_0", bound="a", body=body)
        printers(c, "r")
        c.node("bad", "assert", node="r").node("bad", "lnot", node="r")
        c.add("variable_update", ctx="c", name="SymVar_0", value="0x7").state("r")
        yield c.result()

    c = setup(Case("assert-is-not-logical", "let-metadata-logical-type-and-no-substitution"))
    statement(c, "r", "assert")
    c.node("bad", "assert", node="r").node("bad", "lnot", node="r")
    c.node("q", "forall", children=["v"], body="t").state("q")
    c.node("ok", "assert", node="q").state("ok")
    yield c.result()

    for width in (1, 2, 8, 31, 64, 255, 256, 511):
        for high in sorted({width, min(width+1, 511), 511}):
            c = setup(Case(f"let-raw-{width}-{high}", "unmasked-let-body-caches"), width)
            c.bv("big", 1 << high, 512).binary("raw", "or", "a", "big")
            c.node("r", "let", alias="alias", bound="b", body="raw")
            c.expression(node="r").node("ref", "reference", expr="e")
            c.node("block", "compound", children=["r", "ref"])
            printers(c, "raw", "r", "ref", "block")
            c.add("set_child", node="r", index=2, child="v").state("r", "ref")
            c.add("variable_update", ctx="c", name="SymVar_0", value=hex((1 << width)-1)).state("r", "ref")
            yield c.result()

    for kind in KINDS:
        c = setup(Case(f"root-change-{kind}", "expression-root-cache-suppression"))
        statement(c, "r", kind)
        c.expression(node="r").node("ref", "reference", expr="e")
        c.expression("outer", "ref", id=1).node("outer_ref", "reference", expr="outer")
        for root in ("s", "t", "v", "r"):
            c.add("expression_ast", expr="e", node=root).state("ref", "outer_ref")
        yield c.result()

    for alias in ("", "x", "É中🙂", "has space", "line\nbreak", "a\x00b"):
        c = setup(Case(f"alias-metadata-{len(alias)}-{alias.encode().hex()}", "variable-alias-and-mixed-body-contexts"))
        c.add("context", key="other").variable("w", size=16, id=1, ctx="other")
        c.node("declaration", "declare", node="v").node("q", "forall", children=["v", "w"], body="p")
        c.node("binding", "let", alias=alias, bound="w", body="v", ctx="c")
        c.add("child", key="alias_node", node="binding", index=0)
        c.add("variable_alias", var="sv", value=alias)
        printers(c, "declaration", "q", "binding", "alias_node")
        c.add("variable_alias", var="sv", value="changed").state("declaration", "q", "binding")
        yield c.result()

    for kind in KINDS:
        c = setup(Case(f"ancestor-init-{kind}", "explicit-ancestor-init-and-extra-symbolization"))
        statement(c, "r", kind)
        c.node("ancestor", "compound", children=["r"])
        c.add("add_child", node="r", child="v")
        if kind == "forall":
            c.add("set_child", node="r", index=1, child="v").add("set_child", node="r", index=2, child="p")
        c.add("init", node="r", parents=True).state("r", "ancestor", "v")
        yield c.result()

    # Native hash rotation boundaries. STRING ignores children; its level stays 1.
    for kind in KINDS:
        for depth in (511, 512, 513):
            c = setup(Case(f"depth-{kind}-{depth}", "hash-depth-boundaries"))
            c.add("alias", key="deep", node="v")
            overhead = 2 if kind in ("assert", "forall") else 1
            if kind == "string":
                c.node("r", kind, value="x"*depth)
            else:
                for level in range(1, depth-overhead):
                    c.binary("deep", "add", "deep", "v")
                if kind in ("assert", "forall"):
                    c.binary("predicate", "equal", "deep", "a")
                    if kind == "assert":
                        c.node("r", kind, node="predicate")
                    else:
                        c.node("r", kind, children=["v"], body="predicate")
                elif kind == "compound":
                    c.node("r", kind, children=["deep"])
                elif kind == "let":
                    c.node("r", kind, alias="deep", bound="v", body="deep")
                else:
                    c.node("r", kind, node="v").add("add_child", node="r", child="deep").add("init", node="r", parents=False)
            c.state("r", render=False)
            yield c.result()
