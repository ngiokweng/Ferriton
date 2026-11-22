"""Deterministic native value-object workloads; no path engine simulation."""
from itertools import product


def node(key, kind, **fields):
    return {"op": "node", "key": key, "ctx": "c", "kind": kind, **fields}


def add(path="p", predicate="x", taken=True, source=17, destination=108):
    return {"op": "path_add", "path": path, "node": predicate, "taken": taken,
            "source": source, "destination": destination}


def state(path="p", render=True):
    return {"op": "path_state", "path": path, "render": render}


def case(name, operations, prefix=True):
    ops = [{"op": "context", "key": "c"}, node("x", "bv", value="0x1", size=8),
           node("y", "bv", value="0x2", size=8), {"op": "path_constraint", "key": "p"}] if prefix else []
    return {"name": name, "area": name.split("-")[0], "request": {"ops": ops + operations}}


def all_kinds():
    ops = [
        {"op": "context", "key": "c"},
        {"op": "variable", "key": "v", "type": 2, "origin": 0, "id": 0, "size": 8, "alias": "byte", "comment": ""},
        node("integer", "integer", value="0x10"),
        node("x", "bv", value="0x1", size=8),
        node("y", "bv", value="0x2", size=8),
        node("variable", "variable", var="v"),
        {"op": "expression", "key": "e", "node": "variable", "id": 7, "type": 2, "comment": "shared"},
        node("reference", "reference", expr="e"),
    ]
    roots = ["integer", "x", "variable", "reference"]
    for kind in ("add", "xor", "and", "ashr", "lshr", "mul", "nand", "nor", "or", "sdiv", "shl", "smod", "srem", "sub", "udiv", "urem", "xnor"):
        ops.append(node(kind, kind, left="variable", right="y"))
        roots.append(kind)
    for kind in ("neg", "not", "bswap"):
        ops.append(node(kind, kind, node="variable"))
        roots.append(kind)
    for kind in ("rol", "ror"):
        ops.append(node(kind, kind, node="variable", rot=3))
        roots.append(kind)
    ops += [node("concat", "concat", left="variable", right="y"),
            node("extract", "extract", node="variable", high=5, low=1),
            node("sx", "sx", node="variable", size_ext=8),
            node("zx", "zx", node="variable", size_ext=8)]
    roots += ["concat", "extract", "sx", "zx"]
    for kind in ("sge", "sgt", "sle", "slt", "uge", "ugt", "ule", "ult", "equal", "distinct"):
        ops.append(node(kind, kind, left="variable", right="x"))
        roots.append(kind)
    for kind in ("land", "lor", "lxor", "iff"):
        ops.append(node(kind, kind, left="equal", right="distinct"))
        roots.append(kind)
    ops += [node("lnot", "lnot", node="equal"),
            node("ite", "ite", **{"if": "equal", "then": "x", "else": "y"}),
            node("assert", "assert", node="equal"),
            node("compound", "compound", children=["equal", "distinct"]),
            node("declare", "declare", node="variable"),
            node("forall", "forall", children=["variable"], body="equal"),
            node("let", "let", alias="local", bound="x", body="variable"),
            node("string", "string", value="native\u0000路徑🙂"),
            node("array", "array", index_size=8),
            node("select", "select", array="array", index=1),
            node("store", "store", array="array", index=1, expr="x")]
    roots += ["lnot", "ite", "assert", "compound", "declare", "forall", "let", "string", "array", "select", "store"]
    assert len(roots) == 55
    return ops, roots


def workloads():
    yield case("empty-default-copy-assignment-errors", [
        state(), {"op": "path_taken_node", "path": "p", "key": "missing"},
        {"op": "path_copy", "path": "p", "key": "q"}, state("q"),
        {"op": "path_assign", "path": "p", "source": "p"}, state(),
        add(predicate=None), state(),
    ])
    for width in range(1, 513):
        yield case(f"width-{width}", [
            node("wide", "bv", value=f"0x{((1 << width) - 1):x}", size=width),
            add(predicate="wide", taken=False), state(),
            add(predicate="wide", taken=True, source=(1 << 64) - 1, destination=0), state(),
            {"op": "path_taken_node", "path": "p", "key": "recovered"},
            {"op": "compare", "left": "wide", "right": "recovered"},
        ])
    for length in range(6):
        for flags in product((False, True), repeat=length):
            ops = [add(predicate="x" if index % 2 == 0 else "y", taken=taken,
                       source=17 + index, destination=108 + index) for index, taken in enumerate(flags)]
            ops += [state(), {"op": "path_copy", "path": "p", "key": "q"}, state("q"),
                    {"op": "path_assign", "path": "q", "source": "q"}, state("q")]
            yield case(f"taken-{length}-{''.join(str(int(x)) for x in flags) or 'empty'}", ops)
    addresses = (0, 1, (1 << 32) - 1, 1 << 32, (1 << 63) - 1, 1 << 63, (1 << 64) - 1)
    for source, destination in product(addresses, repeat=2):
        yield case(f"address-{source:x}-{destination:x}", [
            add(source=source, destination=destination),
            add(predicate="y", source=destination, destination=source), state(),
        ])
    for thread in (0, 1, (1 << 31) - 1, 1 << 31, (1 << 32) - 1):
        yield case(f"thread-{thread}", [
            {"op": "path_thread", "path": "p", "value": thread},
            {"op": "path_copy", "path": "p", "key": "q"},
            {"op": "path_thread", "path": "p", "value": thread ^ 0xFFFFFFFF},
            state(), state("q"), {"op": "path_assign", "path": "p", "source": "q"}, state(),
        ])
    comments = ("", "a", "Some comment", "line\nbreak\r\ntab\t", "\u0000", "before\u0000after",
                "路徑約束🙂", "é\u0301İıK", "\\\"'()", "x" * 4096)
    for index, comment in enumerate(comments):
        yield case(f"comment-{index}", [
            add(), {"op": "path_comment", "path": "p", "value": comment},
            {"op": "path_copy", "path": "p", "key": "q"}, state("q"),
            {"op": "path_comment", "path": "p", "value": "replacement"}, state(), state("q"),
            {"op": "path_assign", "path": "p", "source": "q"}, state(),
            {"op": "path_constraint", "key": "empty"},
            {"op": "path_assign", "path": "p", "source": "empty"}, state(),
        ])
    for representation in range(3):
        ops, roots = all_kinds()
        ops.append({"op": "representation", "ctx": "c", "id": representation})
        for root in roots:
            path = f"p_{root}"
            ops += [{"op": "path_constraint", "key": path}, add(path=path, predicate=root), state(path),
                    {"op": "path_copy", "path": path, "key": "copy"}, state("copy")]
        yield case(f"kinds-all-55-r{representation}", ops, prefix=False)

    yield case("copy-independent-vector-metadata-shared-ast", [
        node("root", "add", left="x", right="y"),
        {"op": "node_state", "node": "root", "render": True}, add(predicate="root"),
        {"op": "path_comment", "path": "p", "value": "original"},
        {"op": "path_thread", "path": "p", "value": 10},
        {"op": "path_copy", "path": "p", "key": "q"},
        {"op": "path_constraint", "key": "r"},
        {"op": "path_assign", "path": "r", "source": "q"},
        add(path="q", predicate="y", source=0, destination=0),
        {"op": "path_comment", "path": "q", "value": "copy"},
        {"op": "path_thread", "path": "q", "value": 20},
        {"op": "path_taken_node", "path": "r", "key": "recovered"},
        {"op": "path_branch_node", "path": "q", "index": 0, "key": "branch"},
        {"op": "compare", "left": "root", "right": "recovered"},
        {"op": "compare", "left": "root", "right": "branch"},
        {"op": "set_child", "node": "recovered", "index": 0, "child": "y"},
        state(), state("q"), state("r"),
        {"op": "node_state", "node": "root", "render": True},
        {"op": "path_assign", "path": "q", "source": "q"}, state("q"),
    ])
    yield case("error-null-append-is-atomic", [
        add(), {"op": "path_comment", "path": "p", "value": "keep\u0000all"},
        {"op": "path_thread", "path": "p", "value": 0}, state(),
        add(predicate=None, source=(1 << 64) - 1, destination=(1 << 64) - 1), state(),
        add(predicate="y", taken=False), state(),
    ])
    yield case("symbolic-value-mutation-does-not-change-taken", [
        {"op": "variable", "key": "v", "type": 2, "origin": 0, "id": 9, "size": 8, "alias": "path", "comment": ""},
        node("v", "variable", var="v"), node("pred", "equal", left="v", right="x"),
        add(predicate="pred", taken=True, source=0, destination=0),
        {"op": "path_copy", "path": "p", "key": "q"}, state(),
        {"op": "variable_update", "ctx": "c", "name": "SymVar_9", "value": "0x1"}, state(), state("q"),
        {"op": "variable_update", "ctx": "c", "name": "SymVar_9", "value": "0x2"}, state(), state("q"),
    ])
    yield case("reference-expression-root-is-shared", [
        {"op": "expression", "key": "e", "node": "x", "id": 7, "type": 2, "comment": ""},
        node("ref", "reference", expr="e"), add(predicate="ref"),
        {"op": "path_copy", "path": "p", "key": "q"}, state(),
        {"op": "expression_ast", "expr": "e", "node": "y"}, state(), state("q"),
        {"op": "path_branch_node", "path": "p", "index": 0, "key": "recovered"},
        {"op": "compare", "left": "ref", "right": "recovered"},
    ])
    yield case("lifetime-copy-getter-and-context-retention", [
        node("root", "add", left="x", right="y"),
        {"op": "watch_node", "node": "root", "key": "w"},
        {"op": "watch_context", "ctx": "c", "key": "wc"},
        add(predicate="root"), {"op": "path_copy", "path": "p", "key": "q"},
        {"op": "path_taken_node", "path": "p", "key": "held"},
        {"op": "drop_node", "key": "root"}, {"op": "drop_node", "key": "x"}, {"op": "drop_node", "key": "y"},
        {"op": "drop_context", "key": "c"},
        {"op": "alive_node", "key": "w"}, {"op": "alive_context", "key": "wc"},
        {"op": "drop_path_constraint", "key": "p"}, {"op": "alive_node", "key": "w"},
        {"op": "drop_path_constraint", "key": "q"}, {"op": "alive_node", "key": "w"},
        {"op": "drop_node", "key": "held"},
        {"op": "alive_node", "key": "w"}, {"op": "alive_context", "key": "wc"},
    ])
    yield case("lifetime-assignment-releases-replaced-root", [
        node("root", "add", left="x", right="y"),
        {"op": "watch_node", "node": "root", "key": "w"}, add(predicate="root"),
        {"op": "path_constraint", "key": "empty"}, {"op": "drop_node", "key": "root"},
        {"op": "alive_node", "key": "w"},
        {"op": "path_assign", "path": "p", "source": "empty"},
        {"op": "alive_node", "key": "w"}, state(),
    ])
    yield case("context-crossing-keeps-predicate-context", [
        {"op": "context", "key": "other"},
        {"op": "representation", "ctx": "other", "id": 1},
        {"op": "node", "ctx": "other", "key": "foreign", "kind": "bv", "size": 8, "value": "0xa"},
        add(predicate="foreign"), add(predicate="x", taken=False), state(),
        {"op": "path_copy", "path": "p", "key": "q"},
        {"op": "representation", "ctx": "other", "id": 2}, state(), state("q"),
    ])
    for mode in range(12):
        yield case(f"modes-{mode}-do-not-filter-native-value-object", [
            {"op": "mode", "ctx": "c", "id": mode, "enabled": True},
            add(taken=True), add(taken=False), state(),
            {"op": "mode", "ctx": "c", "id": mode, "enabled": False}, state(),
        ])
