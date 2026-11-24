"""Derive finite callback traces and arithmetic independently from native observations."""

from collections import deque
from itertools import product
import json

ARCHES = ("arm32", "aarch64")
SHAPES = {"walk": (13, 6, 2), "failure": (3, 4, 2), "nested": (2, 2, 1),
          "management": (3, 2, 1), "boundary": (10, 1, 1)}
NULL_ERROR = "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."
NODE_ERROR = "SymbolicSimplification::simplify(): node cannot be null."
KIND_ERROR = "Callbacks::processCallbacks(): Invalid kind of callback for this C++ polymorphism."
ENGINE_ERROR = "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first."
WIDTH_ERROR = "BvaddNode::init(): Must take two nodes of same size."


def workloads():
    """Yield the complete bounded selector domain on both ARM architectures."""
    for arch in ARCHES:
        for family, shape in SHAPES.items():
            for a, b, c in product(*(range(n) for n in shape)):
                yield dict(arch=arch, family=family, a=a, b=b, c=c)


def invalid_requests():
    """Reject malformed JSON, unknown keys and selectors without entering native code."""
    base = dict(arch="arm32", family="walk", a=0, b=0, c=0)
    yield from ("", "{", "null", "true", "[]", "0", '"text"', "NaN")
    for key in base:
        yield json.dumps({k: v for k, v in base.items() if k != key})
    yield json.dumps(base | {"extra": 0})
    for family, shape in SHAPES.items():
        for key, limit in zip(("a", "b", "c"), shape):
            for value in (-1, limit, 1.0, True, None, "0", [], {}):
                yield json.dumps(base | {"family": family, key: value})
    for key in ("arch", "family"):
        for value in (None, [], {}, 1, True, "unknown", "ARM32", "\ud800"):
            yield json.dumps(base | {key: value})


class Node:
    """Small independent DAG model; identity is object identity, arithmetic is Python integers."""

    def __init__(self, kind, width=8, children=(), value=0, target=None):
        self.kind, self.width = kind, width
        self.children, self.value, self.target = list(children), value, target

    def evaluate(self):
        """Calculate the supported finite graph's value without native cached attributes."""
        values = [child.evaluate() for child in self.children]
        if self.kind in ("bv", "variable"):
            return self.value & ((1 << self.width) - 1)
        if self.kind == "add":
            return sum(values) & ((1 << self.width) - 1)
        if self.kind == "xor":
            return values[0] ^ values[1]
        if self.kind == "concat":
            return (values[0] << self.children[1].width) | values[1]
        if self.kind in ("zx", "extract"):
            return values[0] & ((1 << self.width) - 1)
        if self.kind == "equal":
            return int(values[0] == values[1])
        if self.kind == "land":
            return int(all(values))
        if self.kind == "reference":
            return self.target.evaluate()
        if self.kind == "select":
            store = self.children[0]
            return store.children[2].evaluate() if values[1] == store.children[1].evaluate() else 0
        if self.kind == "store":
            return values[2]
        return 0

    def symbolized(self):
        """Derive variable reachability, including a reference's separately owned expression."""
        return self.kind == "variable" or any(child.symbolized() for child in self.children) or (
            self.target is not None and self.target.symbolized())


def bv(value, width=8):
    """Construct one independent constant owner."""
    return Node("bv", width, value=value)


class Model:
    """Generate the specified callback chain and FIFO edge-occurrence traversal."""

    def __init__(self, shape):
        self.leaf = bv(3)
        self.shared = Node("add", children=(self.leaf, bv(5)))
        leaf, shared = self.leaf, self.shared
        if shape == 0: self.input = leaf
        elif shape == 1: self.input = shared
        elif shape == 2: self.input = Node("xor", children=(shared, shared))
        elif shape == 3:
            self.input = Node("concat", 20, (Node("zx", 16, (leaf,)), Node("extract", 4, (bv(5),))))
        elif shape == 4:
            self.input = Node("land", 1, (Node("equal", 1, (shared, bv(8))), Node("equal", 1, (leaf, leaf))))
        elif shape == 5: self.input = Node("reference", target=shared)
        elif shape in (6, 10):
            store = Node("store", 0, (Node("array", 0), bv(2), leaf))
            self.input = Node("select", 8, (store, bv(2))) if shape == 6 else store
        elif shape == 7: self.input = Node("array", 0)
        elif shape == 8: self.input = Node("integer", 0)
        elif shape == 9: self.input = Node("add", children=(Node("variable", value=3), leaf))
        elif shape == 11: self.input = Node("string", 0)
        elif shape == 12:
            self.input = leaf
            for _ in range(64): self.input = Node("add", children=(self.input, bv(1)))
        self.rows, self.calls = [], 0

    def describe(self, label, node, identity=0):
        """Capture expected callback-time metadata and exact retained-owner identities."""
        if node is None:
            self.rows.append([label, identity, "null"])
        else:
            self.rows.append([label, identity, node.kind, node.width, node.evaluate(), node.symbolized(),
                              node is self.input, node is self.shared, node is self.leaf])

    def chain(self, node, rules):
        """Reinject every returned owner into the next callback in registration order."""
        for identity, rule in rules:
            self.calls += 1
            self.describe("visit", node, identity)
            if rule in (1, 4, 5) and node.kind == "bv":
                value = node.evaluate()
                node = bv(value + 1 if rule == 1 else value * 2 if rule == 4 else value, node.width)
            elif rule == 2 and node.kind == "xor" and node.children[0] is node.children[1]:
                node = bv(0, node.width)
            elif rule == 3 and node is self.input:
                node = self.leaf
        return node

    def invoke(self, root, callback, path):
        """Model direct dispatch or BFS; no identity deduplication or implicit reference unroll."""
        root = callback(root)
        if path:
            return root
        queue = deque([root])
        while queue:
            parent = queue.popleft()
            for index, child in enumerate(parent.children):
                if child.width:
                    replacement = callback(child)
                    parent.children[index] = replacement
                    queue.append(replacement)
        return root

    def walk(self, rule, path):
        """Return fully independently derived semantic rows for one walk request."""
        rules = [(0, 1), (1, 4)] if rule == 4 else [(0, rule)]
        result = self.invoke(self.input, lambda n: self.chain(n, rules), path)
        self.describe("result", result)
        for label in ("input", "shared", "leaf"): self.describe(label, getattr(self, label))
        self.rows.append(["calls", self.calls])
        return self.rows


def validate(request, rows):
    """Check exact modeled traces or stated invariants; printer/cache rows remain native evidence."""
    checks = 0

    def require(condition, detail):
        nonlocal checks
        checks += 1
        assert condition, (request, detail, rows)

    def found(label):
        return [row for row in rows if row[0] == label]

    require(isinstance(rows, list) and bool(rows) and not found("fixture-error"), "fixture completes")
    family, a, b, c = (request[k] for k in ("family", "a", "b", "c"))
    semantic = [row for row in rows if row[0] not in ("print", "cache", "edge")]
    if family == "walk":
        expected = Model(a).walk(b, c)
        require(semantic == expected, ("independent complete trace", expected))
        checks += sum(len(row) for row in expected)
    elif family == "failure":
        require(found("retry") and found("visit")[-1][2:5] == ["bv", 8, 3], "retry executes callback after failure")
        require(found("retry")[0][2:5] == ["bv", 8, 4], "retry returns incremented new owner")
        initial = [["add", 8, 15], ["add", 8, 8], ["bv", 8, 7], ["bv", 8, 3]]
        target_reached = c == 0 or b == 0
        expected_visits = 1 if c else b + 1
        require(found("calls") == [["calls", expected_visits]], "failure callback count")
        for row, wanted in zip(found("visit")[:expected_visits], initial):
            require(row[2:5] == wanted, "independent pre-failure BFS order/value")
        if target_reached and not (a == 2 and b == 0):
            require(found("error") == [["error", "result", ("fixture callback failure", NULL_ERROR, WIDTH_ERROR)[a]]], "exact failure stage")
        else:
            require(not found("error"), "unreached failure or unconstrained root-width replacement")
        if a < 2 or not target_reached:
            wanted_input = 16 if c == 0 and b == 3 else 15
            require(found("input")[0][4] == wanted_input, "earlier installed right child survives later callback failure")
    elif family == "nested":
        require(found("nested")[0][2:5] == ["bv", 8, 9], "nested callback returns child")
        require([row[1] for row in found("visit")] == ([0, 1] if b else [0, 1, 0, 0]), "symbolic reentrancy has no suppression")
        require(found("calls") == [["calls", 2 if b else 4]], "nested count")
    elif family == "management":
        visits = (3, 2, 0)[a]
        require(found("calls") == [["calls", visits]], "duplicate/first-removal/clear count")
        require(found("result")[0][2:5] == ["bv", 8, (10, 8, 3)[a]], "ordered chain reinjection after list management")
        require(found("remove-error") == [["remove-error", "Unable to find callback for removal"]], "missing identity error")
    elif family == "boundary":
        error = {0: NODE_ERROR, 2: NULL_ERROR, 4: KIND_ERROR, 5: ENGINE_ERROR, 8: KIND_ERROR}.get(a)
        expected_errors = [["error", "result", error]] if error else []
        if a == 6: expected_errors.append(["error", "null", NODE_ERROR])
        require(found("error") == expected_errors, "entry-point null/configuration/aggregate-kind precedence")
        if a in (1, 9): require(found("result") == [["result", 0, "null"]], "null pass-through without symbolic callbacks")
        if a in (3, 6, 7): require(found("result")[0][2:5] == ["bv", 8, 3], "exact no-transform root")
    for row in found("print"):
        require(row[2] in range(3) and isinstance(row[3], str) and bool(row[3]), "nonempty native printer output")
    return checks
