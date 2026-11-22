"""Native requests with independent checks for the registry contract."""

MAX32 = 2**32 - 1
MAX64 = 2**64 - 1
WIDTH_ZERO = "SymbolicVariable::SymbolicVariable(): Size cannot be zero."
WIDTH_LIMIT = "SymbolicVariable::SymbolicVariable(): Size cannot be greater than triton::bitsize::max_supported."
VAR_UNKNOWN = "SymbolicEngine::getSymbolicVariable(): Unregistred symbolic variable."
VAR_DEAD = "SymbolicEngine::getSymbolicVariable(): This symbolic variable is dead."
VAR_NAME_UNKNOWN = "SymbolicEngine::getSymbolicVariable(): Unregistred or dead symbolic variable."
EXPR_UNKNOWN = "SymbolicEngine::getSymbolicExpression(): symbolic expression id not found"
EXPR_DEAD = "SymbolicEngine::getSymbolicExpression(): symbolic expression is not available anymore"
CONCRETE_LIMIT = "SymbolicEngine::setConcreteVariableValue(): Can not set this value (too big) to this symbolic variable."
NODE_UNKNOWN = "AstContext::updateVariable(): Variable does not exist."
SET_NODE_UNKNOWN = "AstContext::updateVariable(): This symbolic variable is not assigned at any AbstractNode or does not exist."
NODE_VALUE_DEAD = "AstContext::getVariableValue(): This symbolic variable is dead."
NODE_UPDATE_DEAD = "AstContext::updateVariable(): This symbolic variable is dead."
NODE_REUSE_DEAD = "AstContext::variable(): This symbolic variable is dead."
NULL_EXPR = "SymbolicSimplification::simplify(): node cannot be null."
NULL_SLICE = "SymbolicEngine::sliceExpressions(): expr cannot be null."
NULL_ARCH = "SymbolicEngine::SymbolicEngine(): The architecture pointer must be valid."
NO_AST = "SymbolicExpression::getAst(): No AST defined."
SIZE_COLLISION = "AstContext::variable(): Missmatching variable size."


def ok(value):
    return {"result": value}


def error(message):
    return {"error": message}


class Case:
    def __init__(self, name, arch="aarch64"):
        self.name = name
        self.ops = []
        self.checks = {}
        self.op("context", key="c")
        self.engine("e", arch=arch)

    def op(self, action, expected=None, **fields):
        if expected is not None:
            self.checks[len(self.ops)] = expected
        self.ops.append({"op": action, **fields})

    def engine(self, key, *, ctx="c", arch="arm32", expected=None):
        self.op("engine", expected, key=key, arch=arch, ctx=ctx)

    def call(self, action, expected=None, *, engine="e", **fields):
        self.op("engine_" + action, expected, engine=engine, **fields)

    def var(self, key, size, alias="", *, kind=2, origin=0, engine="e", expected=ok(None)):
        self.call("new_variable", expected, engine=engine, key=key, size=size,
                  kind=kind, alias=alias, origin=origin)

    def expr(self, key, node, *, kind=2, comment="", engine="e", expected=ok(None)):
        self.call("new_expression", expected, engine=engine, key=key, node=node,
                  type=kind, comment=comment)

    def node(self, key, kind, *, ctx="c", **fields):
        self.op("node", ok(None), key=key, kind=kind, ctx=ctx, **fields)

    def bv(self, key="b", value=42, size=8, *, ctx="c"):
        self.node(key, "bv", value=hex(value), size=size, ctx=ctx)


def workloads():
    for width in range(1, 513):
        case = Case(f"width-{width}", "arm32" if width % 2 else "aarch64")
        case.var("v", width)
        case.call("get_variable", ok({"id": 0, "size": width, "name": "SymVar_0"}), id=0)
        case.node("n", "variable", var="v")
        maximum = 2**width - 1
        case.call("concrete_set", ok(None), var="v", value=hex(maximum))
        case.call("concrete_get", ok(hex(maximum)), var="v")
        if width < 512:
            case.call("concrete_set", error(CONCRETE_LIMIT), var="v", value=hex(maximum + 1))
            case.call("concrete_get", ok(hex(maximum)), var="v")
        case.expr("x", "n")
        case.call("get_expression", ok({"id": 0, "symbolized": True, "root": ["n"]}), id=0)
        yield case

    for arch in ("arm32", "aarch64"):
        case = Case(f"allocation-{arch}", arch)
        case.engine("missing", arch="null", expected=error(NULL_ARCH))
        for size, failure in ((0, WIDTH_ZERO), (513, WIDTH_LIMIT), (MAX32, WIDTH_LIMIT)):
            case.var("rejected", size, expected=error(failure))
        case.var("v", 8, "λ\0🚀", kind=0, origin=MAX64)
        case.var("r", 512, kind=1, origin=MAX64)
        case.call("get_variable", error(VAR_UNKNOWN), id=0)
        case.call("get_variable", ok({"id": 3, "kind": 0, "origin": MAX64,
                                     "text": "λ\0🚀:8"}), name="λ\0🚀", key="alias")
        case.call("same_variable", ok(True), var="v", other="alias")
        case.call("get_variable", ok({"id": 4, "kind": 1}), name="SymVar_4")
        case.op("variable_alias", ok(None), var="v", value="renamed")
        case.call("get_variable", error(VAR_NAME_UNKNOWN), name="λ\0🚀")
        case.call("get_variable", ok({"id": 3}), name="renamed")
        case.bv()
        case.expr("bad", None, expected=error(NULL_EXPR))
        for kind in (0, 1, 2):
            case.expr(f"x{kind}", "b", kind=kind, comment="text\0λ")
            case.call("get_expression", ok({"id": kind + 1, "type": kind, "comment": "text\0λ"}),
                      id=kind + 1)
        case.call("expressions", ok([1, 2, 3]))
        case.call("variables", ok([3, 4]))
        yield case

    case = Case("weak-variable-and-snapshot")
    case.var("v", 8, "dead")
    case.var("retained", 16, "ast")
    case.var("snapshot", 32)
    case.node("n", "variable", var="retained")
    case.op("drop_variable", ok(None), key="retained")
    case.op("drop_variable", ok(None), key="v")
    case.call("get_variable", error(VAR_DEAD), id=0)
    case.call("get_variable", error(VAR_NAME_UNKNOWN), name="dead")
    case.call("get_variable", error(VAR_DEAD), id=0)
    case.call("variables", ok([1, 2]), key="owner")
    case.call("get_variable", error(VAR_UNKNOWN), id=0)
    case.op("drop_variable", ok(None), key="snapshot")
    case.call("get_variable", ok({"id": 2}), id=2)
    case.call("drop_snapshot", ok(None), key="owner")
    case.call("get_variable", error(VAR_DEAD), id=2)
    case.call("get_variable", ok({"id": 1}), name="ast")
    case.op("drop_node", ok(None), key="n")
    case.call("get_variable", error(VAR_DEAD), id=1)
    yield case

    case = Case("weak-expression-different-cleanup")
    case.bv()
    for i in range(5):
        case.expr(f"x{i}", "b")
    for i in range(3):
        case.op("drop_expression", ok(None), key=f"x{i}")
    case.call("expression_exists", ok(False), id=0)
    case.call("get_expression", error(EXPR_DEAD), id=0)
    case.call("get_expression", error(EXPR_UNKNOWN), id=0)
    case.op("expression_tainted", ok(None), expr="x3", value=True)
    case.call("tainted", ok([3]))
    case.call("get_expression", error(EXPR_UNKNOWN), id=1)
    case.call("expressions", ok([3, 4]), key="owner")
    case.op("drop_expression", ok(None), key="x3")
    case.call("expression_exists", ok(True), id=3)
    case.call("drop_snapshot", ok(None), key="owner")
    case.call("expressions", ok([4]))
    case.call("get_expression", error(EXPR_UNKNOWN), id=3)
    case.call("get_expression", error(EXPR_UNKNOWN), id=MAX64)
    yield case

    case = Case("slice-owns-transitive-reference-dag")
    case.bv()
    case.expr("x", "b")
    case.node("rx", "reference", expr="x")
    case.node("sum", "add", left="rx", right="rx")
    case.expr("y", "sum")
    case.node("ry", "reference", expr="y")
    case.expr("z", "ry")
    case.call("slice", ok([0, 1, 2]), expr="z", key="slice")
    case.call("slice", error(NULL_SLICE), expr=None)
    case.call("get_expression", ok({"id": 0}), id=0, key="found")
    case.call("same_expression", ok(True), expr="x", other="found")
    case.call("remove_volatile", ok(None), expr="x")
    case.call("remove_volatile", ok(None), expr="x")
    case.call("expression_exists", ok(False), id=0)
    case.call("slice", ok([0, 1, 2]), expr="z")
    for label in ("x", "y", "found"):
        case.op("drop_expression", ok(None), key=label)
    case.call("get_expression", error(EXPR_UNKNOWN), id=0)
    case.call("expression_exists", ok(True), id=1)
    case.call("slice", ok([0, 1, 2]), expr="z")
    yield case

    case = Case("reference-node-owns-expression")
    case.bv()
    case.expr("x", "b")
    case.node("reference", "reference", expr="x")
    case.op("drop_expression", ok(None), key="x")
    case.call("get_expression", ok({"id": 0, "root": ["b"]}), id=0)
    case.op("drop_node", ok(None), key="reference")
    case.call("expression_exists", ok(False), id=0)
    case.call("get_expression", error(EXPR_DEAD), id=0)
    case.call("get_expression", error(EXPR_UNKNOWN), id=0)
    yield case

    case = Case("slice-snapshot-owns-each-expression")
    case.bv()
    case.expr("leaf", "b")
    case.node("reference", "reference", expr="leaf")
    case.expr("root", "reference")
    case.call("slice", ok([0, 1]), expr="root", key="owner")
    case.op("drop_expression", ok(None), key="leaf")
    case.op("drop_expression", ok(None), key="root")
    case.op("drop_node", ok(None), key="reference")
    case.call("expression_exists", ok(True), id=0)
    case.call("expression_exists", ok(True), id=1)
    case.call("drop_snapshot", ok(None), key="owner")
    case.call("get_expression", error(EXPR_DEAD), id=0)
    case.call("get_expression", error(EXPR_DEAD), id=1)
    yield case

    case = Case("slice-duplicate-id-keeps-last-traversed-handle")
    case.engine("other", ctx="c")
    case.bv("left_root", value=1)
    case.bv("right_root", value=2)
    case.expr("left", "left_root")
    case.expr("right", "right_root", engine="other")
    case.node("l", "reference", expr="left")
    case.node("r", "reference", expr="right")
    case.node("sum", "add", left="l", right="r")
    case.expr("root", "sum")
    case.call("slice", ok([0, 1]), expr="root", key="owner")
    # Slice's seed owns the traversal graph. Replace its root to release that graph,
    # so only the value stored under the duplicate ID can retain a dependency.
    case.op("expression_ast", ok(None), expr="root", node="left_root")
    for label in ("sum", "l", "r"):
        case.op("drop_node", ok(None), key=label)
    for label in ("left", "right", "root"):
        case.op("drop_expression", ok(None), key=label)
    case.call("get_expression", error(EXPR_DEAD), id=0)
    case.call("get_expression", ok({"id": 0, "root": ["right_root"]}), id=0, engine="other")
    case.call("drop_snapshot", ok(None), key="owner")
    case.call("get_expression", error(EXPR_DEAD), id=0, engine="other")
    yield case

    case = Case("foreign-volatile-removes-same-id")
    case.op("context", key="d")
    case.engine("other", ctx="d")
    case.bv()
    case.bv("foreign_b", ctx="d")
    case.expr("own", "b")
    case.expr("foreign", "foreign_b", engine="other")
    case.call("same_expression", ok(False), expr="own", other="foreign")
    case.call("remove_volatile", ok(None), expr="foreign")
    case.call("expression_exists", ok(False), id=0)
    case.call("expression_exists", ok(True), engine="other", id=0)
    yield case

    for kind in ("zx", "sx"):
        case = Case(f"optimization-{kind}-recursive")
        case.bv()
        case.node("first", kind, size_ext=8, node="b")
        case.node("outer", "sx" if kind == "zx" else "zx", size_ext=8, node="first")
        case.op("mode", ok(None), ctx="c", id=1, enabled=True)
        case.expr("x", "outer", comment="main")
        case.call("expressions", ok([0, 1, 2]))
        case.call("get_expression", ok({"id": 0, "comment": "Extended part - Extended part - main"}), id=0)
        case.call("get_expression", ok({"id": 1, "comment": "Extended part - main"}), id=1)
        case.call("get_expression", ok({"id": 2, "root": ["outer"]}), id=2)
        case.call("slice", ok([0, 1, 2]), expr="x")
        case.expr("reuse", "outer", comment="reused")
        case.call("expressions", ok([0, 1, 2, 3]))
        case.var("v", 8)
        case.node("n", "variable", var="v")
        case.node("extended", kind, size_ext=1, node="n")
        case.expr("variable_root", "extended")
        case.call("slice", ok([4]), expr="variable_root")
        yield case

    case = Case("symbolize-failure-order-and-root-replacement")
    case.bv()
    case.expr("x", "b")
    case.call("symbolize", error(EXPR_UNKNOWN), id=88, size=0, alias="", key="absent")
    case.call("symbolize", error(WIDTH_ZERO), id=0, size=0, alias="", key="bad")
    case.call("symbolize", error(CONCRETE_LIMIT), id=0, size=1, alias="", key="small")
    case.call("get_expression", ok({"root": ["b"], "symbolized": False}), id=0)
    case.call("get_variable", error(VAR_DEAD), id=1)
    case.call("symbolize", ok(None), id=0, size=16, alias="wide", key="v")
    case.call("variable_state", ok({"id": 2, "size": 16, "kind": 2}), var="v")
    case.call("concrete_get", ok("0x2a"), var="v")
    case.call("get_expression", ok({"root": [], "symbolized": True}), id=0)
    case.call("hold_root", ok(None), expr="x", key="new_root")
    case.op("node_state", ok({"width": 16, "value": "0x2a"}), node="new_root")
    case.call("concrete_set", ok(None), var="v", value="0x3")
    case.op("node_state", ok({"width": 16, "value": "0x3"}), node="new_root")
    case.var("unbound", 8)
    case.call("concrete_get", error(NODE_UNKNOWN), var="unbound")
    case.call("concrete_set", error(SET_NODE_UNKNOWN), var="unbound", value="0x3")
    case.call("concrete_set", error(CONCRETE_LIMIT), var="unbound", value="0x100")
    case.op("expression", ok(None), key="empty", id=77, type=2, comment="", node=None)
    case.call("slice", error(NO_AST), expr="empty")
    yield case

    case = Case("shared-context-name-collision-and-tombstone")
    case.call("copy", ok(None), key="copy")
    case.var("first", 8, "first")
    case.var("second", 8, "second", engine="copy")
    case.call("same_variable", ok(False), var="first", other="second")
    case.node("a", "variable", var="first")
    case.node("b", "variable", var="second")
    case.call("concrete_set", ok(None), engine="copy", var="second", value="0x35")
    case.call("concrete_get", ok("0x35"), var="first")
    case.op("drop_variable", ok(None), key="second")
    case.call("get_variable", error(VAR_DEAD), engine="copy", id=0)
    case.op("drop_node", ok(None), key="a")
    case.call("concrete_get", ok("0x35"), var="first")
    case.op("drop_node", ok(None), key="b")
    case.call("get_variable", ok({"alias": "first"}), id=0)
    case.call("concrete_get", error(NODE_VALUE_DEAD), var="first")
    case.call("concrete_set", error(NODE_UPDATE_DEAD), var="first", value="0x1")
    case.op("node", error(NODE_REUSE_DEAD), key="recreated", kind="variable", ctx="c", var="first")
    yield case

    case = Case("copy-assignment-path-and-registry")
    case.op("context", key="d")
    case.engine("dest", ctx="d")
    case.bv()
    case.bv("d_b", ctx="d")
    case.node("predicate", "equal", left="b", right="b")
    case.op("mode", ok(None), ctx="c", id=7, enabled=False)
    case.call("path_push", ok(None), node="predicate", comment="kept")
    case.var("early", 8)
    case.node("early_node", "variable", var="early")
    case.call("concrete_set", ok(None), var="early", value="0x62")
    case.expr("x", "b")
    case.call("copy", ok(None), key="copy")
    case.call("path_pop", ok(None))
    case.call("path_state", ok({"size": 0}))
    case.call("path_state", ok({"size": 1}), engine="copy")
    case.var("a", 16, engine="copy")
    case.var("b", 32)
    case.call("get_variable", ok({"id": 1, "size": 16}), engine="copy", id=1)
    case.call("get_variable", ok({"id": 1, "size": 32}), id=1)
    case.expr("dest_original", "d_b", engine="dest")
    case.call("assign", ok(None), engine="dest", source="copy")
    case.call("get_expression", ok({"id": 0, "root": ["b"]}), engine="dest", id=0)
    case.call("concrete_get", ok("0x62"), engine="dest", var="early")
    case.call("path_state", ok({"size": 1}), engine="dest")
    case.op("mode", ok(None), ctx="c", id=7, enabled=True)
    case.call("path_push", ok(None), engine="dest", node="predicate", comment="skipped")
    case.call("path_state", ok({"size": 1}), engine="dest")
    case.op("mode", ok(None), ctx="c", id=7, enabled=False)
    case.call("assign", ok(None), engine="dest", source="dest")
    case.call("remove_volatile", ok(None), engine="copy", expr="x")
    case.call("expression_exists", ok(False), engine="copy", id=0)
    case.call("expression_exists", ok(True), engine="dest", id=0)
    case.call("drop", ok(None), engine="copy", key="copy")
    case.call("get_variable", ok({"size": 16}), engine="dest", id=1)
    case.var("shared_name", 8)
    case.node("shared_node", "variable", var="shared_name")
    case.call("symbolize", error(SIZE_COLLISION), id=0, size=4, alias="", key="collision",
              engine="dest")
    yield case

    case = Case("copied-weak-tables-expire-and-clean-independently")
    case.bv()
    case.var("v", 8)
    case.expr("x", "b")
    case.call("copy", ok(None), key="copy")
    case.call("get_variable", ok({"id": 0}), id=0, engine="copy", key="found_var")
    case.call("same_variable", ok(True), var="v", other="found_var")
    case.call("get_expression", ok({"id": 0}), id=0, engine="copy", key="found_expr")
    case.call("same_expression", ok(True), expr="x", other="found_expr")
    for label in ("v", "found_var"):
        case.op("drop_variable", ok(None), key=label)
    for label in ("x", "found_expr"):
        case.op("drop_expression", ok(None), key=label)
    case.call("get_expression", error(EXPR_DEAD), id=0)
    case.call("get_expression", error(EXPR_UNKNOWN), id=0)
    case.call("get_expression", error(EXPR_DEAD), id=0, engine="copy")
    case.call("variables", ok([]))
    case.call("get_variable", error(VAR_UNKNOWN), id=0)
    case.call("get_variable", error(VAR_DEAD), id=0, engine="copy")
    case.call("drop", ok(None), key="e")
    case.var("next_var", 8, engine="copy")
    case.expr("next_expr", "b", engine="copy")
    case.call("get_variable", ok({"id": 1}), id=1, engine="copy")
    case.call("get_expression", ok({"id": 1}), id=1, engine="copy")
    yield case


def unordered_probe():
    case = Case("unordered-native-selection")
    case.bv()
    for i in range(3):
        case.var(f"v{i}", 8, "collision" if i < 2 else "SymVar_0")
        case.expr(f"x{i}", "b")
        case.op("expression_tainted", ok(None), expr=f"x{i}", value=True)
    case.call("get_variable", name="collision")
    case.call("get_variable", name="SymVar_0")
    case.call("tainted", raw_order=True)
    return case
