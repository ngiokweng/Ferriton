"""Deterministic native PathManager workloads, without host-side algorithms."""
from itertools import product

MAX32 = (1 << 32) - 1
MAX64 = (1 << 64) - 1


def node(key, kind, **fields):
    return {"op": "node", "key": key, "ctx": "c", "kind": kind, **fields}


def branch(predicate, taken=True, source=0, destination=0):
    return {"predicate": predicate, "taken": taken, "source": source, "destination": destination}


def session(operations, *, manager="m", prefix=True):
    return {"ops": ([{"op": "context", "key": "c"},
                     {"op": "path_manager", "key": manager, "ctx": "c"}] if prefix else []) + operations}


def stored_path(key, branches, *, thread=MAX32, comment=""):
    result = [{"op": "path_constraint", "key": key}]
    for value in branches:
        result.append({"op": "path_add", "path": key, "node": value["predicate"],
                       "taken": value["taken"], "source": value["source"],
                       "destination": value["destination"]})
    result.extend([{"op": "path_thread", "path": key, "value": thread},
                   {"op": "path_comment", "path": key, "value": comment}])
    return result


def push_stored(key, branches, *, thread=MAX32, comment="", manager="m"):
    return stored_path(key, branches, thread=thread, comment=comment) + [
        {"op": "path_manager_push_path", "manager": manager, "path": key}]


def case(name, operations):
    request = session(operations)
    assert len(request["ops"]) <= 1000
    return {"name": name, "area": name.split("-")[0], "request": request}


def scalar_nodes():
    return [node("zero", "bv", value="0x0", size=8),
            node("one", "bv", value="0x1", size=8),
            node("two", "bv", value="0x2", size=8),
            node("one_bit", "bv", value="0x1", size=1),
            node("wide", "bv", value="0x1234", size=32),
            node("eq", "equal", left="one", right="two"),
            node("eq_true", "equal", left="one_bit", right="one_bit"),
            node("neq", "distinct", left="one", right="two"),
            node("not_eq", "lnot", node="eq")]


def workloads():
    # Empty object, independent vector operations and direct native range edges.
    for size in range(6):
        ops = scalar_nodes()
        for index in range(size):
            ops += push_stored(f"p{index}", [branch("eq_true", index % 2 == 0,
                                                       100 + index, 200 + index)],
                               thread=(index % 3), comment=f"p{index}")
        ops.append({"op": "path_manager_state", "manager": "m"})
        for start, end in product(range(size + 2), repeat=2):
            ops.append({"op": "path_manager_range", "manager": "m", "start": start,
                        "end": end, "render": False})
        for thread in (0, 1, 2, MAX32):
            ops.append({"op": "path_manager_thread", "manager": "m", "thread": thread,
                        "render": False})
        ops += [{"op": "path_manager_pop", "manager": "m"},
                {"op": "path_manager_state", "manager": "m"},
                {"op": "path_manager_clear", "manager": "m"},
                {"op": "path_manager_pop", "manager": "m"},
                {"op": "path_manager_state", "manager": "m"}]
        yield case(f"ranges-count-{size}", ops)

    # PathManager copy/assignment copies list contents and shares mode/context.
    yield case("copy-assign-independent-path-vectors", scalar_nodes() +
               push_stored("p", [branch("eq", True, 0x1234, 0x5678)], thread=11,
                           comment="first\u0000comment") + [
                   {"op": "path_manager_copy", "manager": "m", "key": "copy"},
                   {"op": "path_manager_state", "manager": "copy"},
                   {"op": "path_manager_pop", "manager": "m"},
                   {"op": "path_manager_state", "manager": "m"},
                   {"op": "path_manager_state", "manager": "copy"},
                   {"op": "path_manager_assign", "manager": "m", "source": "copy"},
                   {"op": "path_manager_state", "manager": "m"},
                   {"op": "path_manager_assign", "manager": "m", "source": "m"},
                   {"op": "path_manager_clear", "manager": "copy"},
                   {"op": "path_manager_state", "manager": "m"},
                   {"op": "path_manager_state", "manager": "copy"}])

    yield case("copy-shares-mode-and-ast-context", scalar_nodes() + [
        {"op": "path_manager_copy", "manager": "m", "key": "copy"},
        {"op": "mode", "ctx": "c", "id": 7, "enabled": False},
        {"op": "path_manager_push_node", "manager": "m", "node": "eq", "comment": "manager"},
        {"op": "path_manager_push_node", "manager": "copy", "node": "neq", "comment": "copy"},
        {"op": "path_manager_state", "manager": "m"},
        {"op": "path_manager_state", "manager": "copy"},
        {"op": "mode", "ctx": "c", "id": 7, "enabled": True},
        {"op": "path_manager_push_node", "manager": "m", "node": "eq", "comment": "skipped"},
        {"op": "path_manager_push_node", "manager": "copy", "node": "neq", "comment": "skipped"},
        {"op": "path_manager_state", "manager": "m"},
        {"op": "path_manager_state", "manager": "copy"}])

    yield case("assignment-rebinds-shared-context-and-modes", scalar_nodes() + [
        {"op": "context", "key": "c2"},
        {"op": "path_manager", "key": "source_manager", "ctx": "c2"},
        {"op": "mode", "ctx": "c2", "id": 7, "enabled": False},
        node("one2", "bv", ctx="c2", value="0x1", size=8),
        node("two2", "bv", ctx="c2", value="0x2", size=8),
        node("foreign", "equal", ctx="c2", left="one2", right="two2"),
        {"op": "path_manager_assign", "manager": "m", "source": "source_manager"},
        {"op": "path_manager_push_node", "manager": "m", "node": "foreign", "comment": "rebound"},
        {"op": "path_manager_state", "manager": "m"},
        {"op": "mode", "ctx": "c", "id": 7, "enabled": False},
        {"op": "path_manager_push_node", "manager": "m", "node": "foreign", "comment": "source mode wins"},
        {"op": "path_manager_state", "manager": "m"},
        {"op": "mode", "ctx": "c2", "id": 7, "enabled": True},
        {"op": "path_manager_push_node", "manager": "m", "node": "foreign", "comment": "skip"},
        {"op": "path_manager_state", "manager": "m"}])

    # Ordered prefix folding and empty/all-false first-taken failures.
    for flags in product((False, True), repeat=3):
        ops = scalar_nodes()
        for index, taken in enumerate(flags):
            ops += push_stored(f"p{index}", [branch("eq_true" if index % 2 == 0 else "neq",
                                                        taken, 17 + index, 108 + index)],
                               thread=index % 2, comment=str(index))
        ops += [{"op": "path_manager_state", "manager": "m"},
                {"op": "path_manager_reachable", "manager": "m", "address": 110,
                 "render": False},
                {"op": "path_manager_pop", "manager": "m"},
                {"op": "path_manager_state", "manager": "m"}]
        yield case("fold-flags-" + "".join(str(int(value)) for value in flags), ops)

    # Direct branch reachability: source, destination, dynamic equality and
    # duplicate output paths are separate observable records.
    for source, destination in ((17, 108), (108, 17), (0, 108), (17, 0),
                                (0, 0), (MAX64, 1)):
        for taken in (False, True):
            ops = scalar_nodes() + push_stored("p", [branch("eq", taken, source, destination)])
            for address in (source, destination, 0, 20, MAX64):
                ops.append({"op": "path_manager_reachable", "manager": "m",
                            "address": address, "render": True})
            yield case(f"reach-single-{source:x}-{destination:x}-{int(taken)}", ops)

    for flags in product((False, True), repeat=2):
        ops = scalar_nodes() + push_stored("p", [branch("eq", flags[0], 17, 108),
                                                   branch("not_eq", flags[1], 17, 23)])
        for address in (17, 108, 23, 20, 0):
            ops.append({"op": "path_manager_reachable", "manager": "m",
                        "address": address, "render": False})
        ops.append({"op": "path_manager_state", "manager": "m"})
        yield case(f"reach-multiple-{int(flags[0])}-{int(flags[1])}", ops)

    # Instruction/expression path construction: constants, direct branches,
    # ITE arms, wrapped ITEs, address truncation, thread ID and exact zero width.
    widths = (1, 8, 16, 32, 64, 128, 256, 512)
    for width in widths:
        value = (1 << width) - 1
        ops = [{"op": "mode", "ctx": "c", "id": 7, "enabled": False},
               node("pc", "bv", value=f"0x{value:x}", size=width),
               {"op": "expression", "key": "expr", "node": "pc", "id": 5,
                "type": 2, "comment": ""},
               {"op": "instruction", "key": "ins", "address": MAX64, "thread": MAX32},
               {"op": "path_manager_push_expr", "manager": "m", "instruction": "ins",
                "expr": "expr"},
               {"op": "path_manager_state", "manager": "m"}]
        yield case(f"instruction-direct-width-{width}", ops)

    for condition_value in (False, True):
        for then_value, else_value in ((0x108, 0x117), (0x108, 0x108),
                                       (0, MAX64), (MAX64, 0)):
            ops = [{"op": "mode", "ctx": "c", "id": 7, "enabled": False},
                   node("left", "bv", value="0x1", size=8),
                   node("right", "bv", value="0x1" if condition_value else "0x2", size=8),
                   node("condition", "equal", left="left", right="right"),
                   node("yes", "bv", value=f"0x{then_value:x}", size=64),
                   node("no", "bv", value=f"0x{else_value:x}", size=64),
                   node("ite", "ite", **{"if": "condition", "then": "yes", "else": "no"}),
                   {"op": "expression", "key": "expr", "node": "ite", "id": 19,
                    "type": 2, "comment": ""},
                   {"op": "instruction", "key": "ins", "address": 17, "thread": 4},
                   {"op": "path_manager_push_expr", "manager": "m", "instruction": "ins",
                    "expr": "expr"},
                   {"op": "path_manager_state", "manager": "m"}]
            yield case(f"instruction-ite-{int(condition_value)}-{then_value:x}-{else_value:x}", ops)

    ops = [{"op": "mode", "ctx": "c", "id": 7, "enabled": False},
           node("a", "bv", value="0x1", size=8), node("b", "bv", value="0x2", size=8),
           node("condition", "equal", left="a", right="b"),
           node("yes", "bv", value="0x1234", size=32), node("no", "bv", value="0x5678", size=32),
           node("ite", "ite", **{"if": "condition", "then": "yes", "else": "no"}),
           node("zext", "zx", node="ite", size_ext=8),
           {"op": "expression", "key": "expr", "node": "zext", "id": 20, "type": 2, "comment": ""},
           {"op": "instruction", "key": "ins", "address": 0x1000, "thread": 23},
           {"op": "path_manager_push_expr", "manager": "m", "instruction": "ins", "expr": "expr"},
           {"op": "path_manager_state", "manager": "m"}]
    yield case("instruction-zx-ite-preserves-original-target-and-width", ops)

    # Mode precedence differs between the instruction and AST overloads.
    for pc_tracking, only_tainted, tainted in product((False, True), repeat=3):
        ops = scalar_nodes() + [
               {"op": "mode", "ctx": "c", "id": 7, "enabled": pc_tracking},
               {"op": "mode", "ctx": "c", "id": 6, "enabled": only_tainted},
               node("integer", "integer", value="0x10"),
               {"op": "expression", "key": "expr", "node": "integer", "id": 25,
                "type": 2, "comment": ""},
               {"op": "expression_taint", "expr": "expr", "value": tainted},
               {"op": "instruction", "key": "ins", "address": 0x2000, "thread": 42},
               {"op": "path_manager_push_expr", "manager": "m", "instruction": "ins",
                "expr": "expr"},
               {"op": "path_manager_state", "manager": "m"},
               node("node_logical", "equal", left="one", right="two"),
               {"op": "path_manager_push_node", "manager": "m", "node": "node_logical",
                "comment": "PC modes apply; taint mode does not"},
               {"op": "path_manager_state", "manager": "m"}]
        yield case(f"mode-precedence-{int(pc_tracking)}-{int(only_tainted)}-{int(tainted)}", ops)

    # Symbolic expression and node paths use the shared symbolic-variable and
    # reference graph, without an execution engine or a solver.
    ops = [{"op": "mode", "ctx": "c", "id": 7, "enabled": False},
           {"op": "variable", "key": "v", "type": 2, "origin": 0, "id": 7,
            "size": 32, "alias": "pc", "comment": ""},
           node("ip", "variable", var="v"),
           node("target", "bv", value="0x1234", size=32),
           node("branch_condition", "equal", left="ip", right="target"),
           node("symbolic_pc", "ite", **{"if": "branch_condition", "then": "target", "else": "ip"}),
           {"op": "expression", "key": "expr", "node": "symbolic_pc", "id": 28,
            "type": 2, "comment": ""},
           {"op": "expression_taint", "expr": "expr", "value": True},
           {"op": "instruction", "key": "ins", "address": 0x8000, "thread": MAX32},
           {"op": "path_manager_push_expr", "manager": "m", "instruction": "ins",
            "expr": "expr"},
           {"op": "path_manager_state", "manager": "m"},
           {"op": "mode", "ctx": "c", "id": 7, "enabled": True},
           {"op": "path_manager_push_node", "manager": "m", "node": "branch_condition",
            "comment": "symbolic comment"},
           {"op": "path_manager_state", "manager": "m"}]
    yield case("symbolized-variable-ite-and-symbolic-node", ops)

    # Empty/missing-root expression, nonlogical node validation, and path folds.
    yield case("errors-expression-root-order-and-node-sort", [
        {"op": "mode", "ctx": "c", "id": 7, "enabled": False},
        {"op": "expression", "key": "missing", "node": None, "id": 1, "type": 2, "comment": ""},
        {"op": "instruction", "key": "ins", "address": 1, "thread": 0},
        {"op": "path_manager_push_expr", "manager": "m", "instruction": "ins", "expr": "missing"},
        node("not_logical", "bv", value="0x1", size=8),
        {"op": "path_manager_push_node", "manager": "m", "node": "not_logical", "comment": ""},
        {"op": "path_manager_state", "manager": "m"}])

    yield case("errors-zero-width-after-mode-filters", [
        {"op": "mode", "ctx": "c", "id": 7, "enabled": True},
        node("integer", "integer", value="0x10"),
        {"op": "expression", "key": "expr", "node": "integer", "id": 1, "type": 2, "comment": ""},
        {"op": "instruction", "key": "ins", "address": 1, "thread": 0},
        {"op": "path_manager_push_expr", "manager": "m", "instruction": "ins", "expr": "expr"},
        {"op": "mode", "ctx": "c", "id": 7, "enabled": False},
        {"op": "mode", "ctx": "c", "id": 6, "enabled": True},
        {"op": "path_manager_push_expr", "manager": "m", "instruction": "ins", "expr": "expr"},
        {"op": "mode", "ctx": "c", "id": 6, "enabled": False},
        {"op": "path_manager_push_expr", "manager": "m", "instruction": "ins", "expr": "expr"},
        {"op": "path_manager_state", "manager": "m"}])

    yield case("raw-path-append-does-not-filter-predicate-category", scalar_nodes() +
               push_stored("p", [branch("one", True, 17, 108)]) + [
                   {"op": "path_manager_state", "manager": "m"}])
    yield case("nonlogical-path-predicate-error-preserves-append", scalar_nodes() + [
        {"op": "path_constraint", "key": "p"},
        {"op": "path_add", "path": "p", "node": "one", "taken": True,
         "source": 17, "destination": 108},
        {"op": "path_manager_push_path", "manager": "m", "path": "p"},
        {"op": "path_manager_state", "manager": "m"},
        {"op": "path_manager_reachable", "manager": "m", "address": 17,
         "render": False}])

    # Native sort-independent direct path API stores duplicates, empty and
    # all-false values without validation; first-taken rules belong to queries.
    for length in range(4):
        ops = scalar_nodes()
        flags = tuple(index % 2 == 0 for index in range(length))
        branches = [branch("eq_true", value, 0, 0) for value in flags]
        ops += push_stored("p", branches, thread=MAX32)
        ops += [{"op": "path_manager_state", "manager": "m"},
                {"op": "path_manager_reachable", "manager": "m", "address": 0, "render": False},
                {"op": "path_manager_pop", "manager": "m"},
                {"op": "path_manager_pop", "manager": "m"},
                {"op": "path_manager_state", "manager": "m"}]
        yield case(f"empty-duplicate-branch-length-{length}", ops)
