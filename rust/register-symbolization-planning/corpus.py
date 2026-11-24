"""Generate finite native witnesses and independently check register-symbolization stages."""

from itertools import product
import json

ARCHES = ("arm32", "aarch64")
TARGETS = ("parent", "subregister", "byte", "flag", "immutable")
MODES = ("plain", "replace", "nested_volatile", "nested_symbolize", "symbolic_failure",
         "wrong_width", "null_return", "read_failure", "read_nested", "read_nested_failure",
         "variable_write_failure", "assignment_write_failure", "write_nested",
         "write_nested_failure", "variable_mutation", "assignment_ast_mutation",
         "preservation_read_failure", "preservation_read_nested", "preservation_read_nested_failure")
WIDTH_ERROR = "SymbolicEngine::assignSymbolicExpressionToRegister(): The size of the symbolic expression is not equal to the target register."
VALUE_ERROR = "SymbolicEngine::setConcreteVariableValue(): Can not set this value (too big) to this symbolic variable."
IMMUTABLE_ERROR = "SymbolicEngine::symbolizeRegister(): This register is immutable"
NULL_ERROR = "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."
DEAD_VALUE = "error: AstContext::getVariableValue(): This symbolic variable is dead."


def workloads():
    """Yield the bounded matrix, omitting ARM32's absent immutable register."""
    for arch, target, mode, optimized, prepopulate, seed in product(
        ARCHES, TARGETS, MODES, range(2), range(2), range(2)
    ):
        if arch == "arm32" and target == "immutable":
            continue
        yield dict(arch=arch, target=target, mode=mode, optimized=optimized,
                   prepopulate=prepopulate, seed=seed)


def invalid_requests():
    """Yield malformed JSON, bad keys, invalid selectors and noninteger flags."""
    base = next(workloads())
    yield from ("", "{", "null", "true", "[]", "0", '"text"', "NaN")
    for key in base:
        yield json.dumps({name: value for name, value in base.items() if name != key})
        for value in (None, [], {}, True, -1, 2.5, "unknown", "\ud800"):
            yield json.dumps(base | {key: value})
    yield json.dumps(base | {"extra": 0})
    yield json.dumps(base | {"target": "immutable"})
    for key in ("optimized", "prepopulate", "seed"):
        for token in ("0.0", "0e0", "false", "1e9999"):
            yield canonical(base).replace(f'"{key}":0', f'"{key}":{token}')


def canonical(request):
    """Serialize a domain request with stable keys and separators."""
    return json.dumps(request, sort_keys=True, separators=(",", ":"))


def validate(request, rows):
    """Check source-derived counters, stage order, writes, values and selected weak lifetimes.

    Exact AST traversal rows and fields not asserted here are native regression
    evidence. These assertions cover only this finite observer's bounded domain.
    """
    checks = 0

    def check(value):
        nonlocal checks
        checks += 1
        assert value, (request, rows)

    def found(label):
        return [row for row in rows if row[0] == label]

    def one(label):
        values = found(label)
        check(len(values) == 1)
        return values[0]

    check(isinstance(rows, list) and bool(rows) and not found("fixture-error"))
    arch, target, mode = (request[key] for key in ("arch", "target", "mode"))
    pre, seed = request["prepopulate"], request["seed"]
    mutable = target != "immutable"
    parent_width = (1 if target == "flag" else 128 if arch == "aarch64" and target == "byte"
                    else 64 if arch == "aarch64" else 32)
    width = (8 if target == "byte" else (32 if arch == "aarch64" else 16)
             if target == "subregister" else parent_width)
    initial = (0 if not mutable else seed if target == "flag" else
               (0x123456789ABCDEF0 if arch == "aarch64" else 0x12345678) if seed else 3)
    captured = initial & ((1 << width) - 1) if arch == "aarch64" else initial
    preserve = mutable and width < parent_width
    initial_nested = mutable and mode in ("read_nested", "read_nested_failure")
    preservation_nested = preserve and mode in ("preservation_read_nested", "preservation_read_nested_failure")
    nested_read = initial_nested or preservation_nested
    first_fail = mode == "read_failure" or mode == "read_nested_failure"
    preservation_fail = preserve and mode in ("preservation_read_failure", "preservation_read_nested_failure")
    too_big = mutable and not first_fail and not preservation_fail and captured >= (1 << width)
    can_write = mutable and not first_fail and not preservation_fail and not too_big
    nested_write = can_write and mode in ("write_nested", "write_nested_failure")
    early_write_fail = can_write and mode in ("variable_write_failure", "write_nested_failure")
    allocates = can_write and not early_write_fail
    nested_symbolic = allocates and mode == "nested_symbolize"
    nested_expression = allocates and mode in ("nested_volatile", "symbolic_failure")
    outer_var = pre + int(initial_nested)
    outer_expr = pre + int(nested_read) + int(nested_write)
    next_var = pre + int(nested_read) + int(mutable and not first_fail) + int(nested_write) + int(nested_symbolic)
    next_expr = pre + int(nested_read) + int(nested_write) + int(allocates) + int(nested_symbolic) + int(nested_expression)

    if first_fail:
        error = "symbolization read failure"
    elif preservation_fail:
        error = "symbolization preservation read failure"
    elif not mutable:
        error = IMMUTABLE_ERROR
    elif too_big:
        error = VALUE_ERROR
    elif mode == "variable_write_failure":
        error = "symbolization variable write failure"
    elif mode == "write_nested_failure":
        error = "symbolization nested write failure"
    elif mode == "symbolic_failure":
        error = "symbolization symbolic failure"
    elif mode == "null_return":
        error = NULL_ERROR
    elif mode == "wrong_width":
        error = WIDTH_ERROR
    elif mode == "assignment_write_failure":
        error = "symbolization assignment write failure"
    else:
        error = None
    success = error is None
    assigned = allocates and mode not in ("symbolic_failure", "null_return", "wrong_width")
    check(found("error") == ([["error", error]] if error else []))
    check(one("next-ids")[1:] == [next_expr, next_var])
    check(one("target")[3] == width)
    check(one("target")[6:] == [parent_width, mutable])
    check(one("before")[1:] == [initial, 0 if pre and mutable else -1, [0] if pre else [], [0] if pre else []])
    check(bool(found("result")) == success)

    # These counters follow public stage boundaries, independently of AST shape.
    expected_reads = 1 + int(preserve and not first_fail) + int(nested_write) + int(nested_symbolic)
    expected_writes = int(can_write) + int(assigned) + 2 * int(nested_read) + 2 * int(nested_symbolic)
    # Explicit retry dispatch is suppressed only when a concrete callback threw.
    retry = mode in ("variable_write_failure", "assignment_write_failure", "write_nested_failure") and not can_write
    if retry:
        check(not found("retry-write"))
    check(len(found("read")) == expected_reads)
    check(len(found("write")) == expected_writes)
    check(bool(found("visit")) == (allocates or nested_read or nested_write))
    for label, limit in (("read", expected_reads), ("write", expected_writes)):
        check([row[1] for row in found(label)] == list(range(1, limit + 1)))

    owner_id = (outer_expr if assigned else pre if nested_write else pre if nested_read
                else 0 if pre and mutable else -1)
    # A nested initial read consumes the first available expression ID, not 0.
    check(one("after")[2] == owner_id)
    check(one("owner")[1] == owner_id)
    final_value = (0 if target == "flag" else 2) if success and mode == "replace" else initial
    if success and mode == "variable_mutation":
        final_value = (initial & ~((1 << width) - 1)) | (0 if target == "flag" else 1)
    check(one("after")[1] == final_value)
    check(one("released")[1] == final_value)
    if assigned:
        owner = one("owner")
        expected_root_value = 0 if mode == "assignment_ast_mutation" else final_value
        check(owner[2:] == [1, one("target")[4], parent_width, expected_root_value,
                            mode not in ("replace", "assignment_ast_mutation")])
        last_write = found("write")[-1]
        check(last_write[2:] == [one("target")[4], final_value])
        state = found("write-state")[-1]
        check(state[1:3] == [initial, outer_expr])
        check(outer_expr in state[3] and outer_var in state[4])

    if can_write:
        # Locate the outer first SET even when an initial GET already symbolized the parent.
        at = 2 if nested_read else 0
        first_write = found("write")[at]
        canonical_name = {"low-word": "r0", "low-byte": "r0"}.get(one("target")[1], one("target")[1])
        check(first_write[2:] == [canonical_name, captured])
        state = found("write-state")[at]
        check(outer_var in state[4] and outer_expr not in state[3])
        check(state[1] == initial)
        index = rows.index(first_write)
        variable_rows = []
        for row in rows[index + 2:]:
            if row[0] != "write-variable":
                break
            variable_rows.append(row)
        outer = [row for row in variable_rows if row[1] == outer_var]
        check(len(outer) == 1 and outer[0][2:] == [1, one("target")[2], width, "outer 雪", captured])

    if preserve and not first_fail:
        # The preservation GET happens after variable publication, with its value still zero.
        read = found("read")[1]
        index = rows.index(read)
        state = rows[index + 1]
        check(state[0] == "read-state" and outer_var in state[4])
        published = []
        for row in rows[index + 2:]:
            if row[0] != "read-variable":
                break
            published.append(row)
        check(any(row[1] == outer_var and row[6] == 0 for row in published))

    if allocates:
        visits = [i for i, row in enumerate(rows) if row[0] == "visit" and row[1] == 0]
        check(bool(visits))
        first = rows[visits[0] + 1]
        check(first[0] == "visit-state" and outer_var in first[4] and outer_expr not in first[3])
        check(rows[visits[0]][4] == ((initial & ~((1 << width) - 1)) | (0 if target == "flag" else 1)
                                    if mode == "variable_mutation" else initial))

    if success:
        result = one("result")
        check(result[1:6] == [outer_var, 1, one("target")[2], width, "outer 雪"])
        check(outer_var in one("after")[4])
        if mode in ("replace", "assignment_ast_mutation"):
            check(result[6] == DEAD_VALUE)
            check(outer_var not in one("released")[4])
        else:
            check(result[6] == (0 if target == "flag" else 1) if mode == "variable_mutation" else result[6] == captured)
            check(outer_var in one("released")[4])
    if success and mode == "assignment_ast_mutation":
        during = [row for row in found("mutation-variable") if row[1] == outer_var]
        check(len(during) == 1 and during[0][6] == captured)
    if mode in ("read_failure", "read_nested_failure") or preservation_fail:
        check(found("retry-read") == [["retry-read", initial]])
    if can_write and mode in ("variable_write_failure", "assignment_write_failure", "write_nested_failure"):
        check(found("retry-write") == [["retry-write", 0 if target == "flag" else 3]])
    for label in ("before", "read-state", "write-state", "visit-state", "after", "released"):
        for row in found(label):
            check(row[3] == sorted(set(row[3])) and all(0 <= i < next_expr for i in row[3]))
            check(row[4] == sorted(set(row[4])) and all(0 <= i < next_var for i in row[4]))
    check([row[1] for row in found("live-variable")] == one("after")[4])
    return checks
