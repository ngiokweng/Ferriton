"""Generate bounded witnesses and independently check direct memory-symbolization contracts."""

from itertools import product
import json

ARCHES = ("arm32", "aarch64")
TARGETS = ("byte", "word", "dword", "wide")
STORAGE = ("bitvector", "aligned", "array", "array_aligned")
MODES = ("plain", "replace", "nested_volatile", "nested_symbolize", "symbolic_failure",
         "wrong_width", "null_return", "read_failure", "read_nested", "read_nested_failure",
         "write_failure", "write_nested", "write_nested_failure", "variable_mutation",
         "read_retarget", "read_shrink", "read_grow", "late_failure")
VALUE_ERROR = "SymbolicEngine::setConcreteVariableValue(): Can not set this value (too big) to this symbolic variable."
NULL_ERROR = "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."
DEAD_VALUE = "error: AstContext::getVariableValue(): This symbolic variable is dead."


def workloads():
    """Yield all small-access scenarios and a plain 512-bit boundary matrix."""
    for arch, target, storage, mode, optimized, prepopulate, address in product(
        ARCHES, TARGETS, STORAGE, MODES, range(2), range(2), range(2)
    ):
        if target == "wide" and mode != "plain":
            continue
        yield dict(arch=arch, target=target, storage=storage, mode=mode,
                   optimized=optimized, prepopulate=prepopulate, address=address)


def canonical(request):
    """Serialize request keys and separators deterministically."""
    return json.dumps(request, sort_keys=True, separators=(",", ":"))


def invalid_requests():
    """Yield malformed input, invalid selectors and noninteger flag tokens."""
    base = next(workloads())
    yield from ("", "{", "null", "true", "[]", "0", '"text"', "NaN")
    for key in base:
        yield json.dumps({name: value for name, value in base.items() if name != key})
        for value in (None, [], {}, True, -1, 2.5, "unknown", "\ud800"):
            yield json.dumps(base | {key: value})
    yield json.dumps(base | {"extra": 0})
    for key in ("optimized", "prepopulate", "address"):
        for token in ("0.0", "0e0", "false", "1e9999"):
            yield canonical(base).replace(f'"{key}":0', f'"{key}":{token}')


def validate(request, rows):
    """Check modeled snapshots, publication, captured writes, IDs and installation metadata.

    Only the fields asserted here are independently modeled. AST traversal,
    unasserted weak memberships and projections remain native regression evidence.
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
    size = (1, 2, 4, 64)[TARGETS.index(request["target"])]
    address = (1 << 64) - 2 if request["address"] else 0x1000
    mode, pre = request["mode"], request["prepopulate"]
    array = request["storage"] in ("array", "array_aligned")
    aligned = request["storage"] == "aligned"
    initial = int.from_bytes(bytes(0x30 + i % 16 for i in range(size)), "little")
    captured = (int.from_bytes(bytes(0x70 + i % 16 for i in range(size)), "little")
                if mode == "read_retarget" else 0x70 if mode == "read_shrink" else initial)
    addresses = sorted((address + offset) % (1 << 64) for offset in range(size))
    before_expressions = pre * (size + int(aligned or array))
    check(one("target") == ["target", address, size])
    check(one("before") == ["before", initial, list(range(before_expressions)),
                            [0] if pre else [], addresses if pre else []])
    live_address = 0x4000 if mode in ("read_retarget", "read_shrink", "read_grow") else address
    live_size = 1 if mode == "read_shrink" else 64 if mode == "read_grow" else size
    check(one("live-memory") == ["live-memory", live_address, live_size])
    check(one("after")[1] == captured)
    check(one("released")[1] == captured)

    read_rows = found("read")
    expected_reads = 1 + int(mode in ("nested_symbolize", "write_nested", "write_nested_failure"))
    if array and mode in ("write_failure", "write_nested_failure"):
        expected_reads += size
    check(len(read_rows) == expected_reads)
    check(read_rows[0] == ["read", 1, 0, address, size])
    check(found("read-state")[0] == ["read-state", *one("before")[1:]])
    first_read = rows.index(read_rows[0])
    first_state = rows.index(found("read-state")[0])
    check(first_read < first_state)

    # A GET observes only prior variables; the outer variable is not allocated yet.
    read_end = next((i for i in range(first_state + 1, len(rows))
                     if rows[i][0] != "read-variable"), len(rows))
    check([row[1] for row in rows[first_state + 1:read_end]] == ([0] if pre else []))
    for row in rows[first_state + 1:read_end]:
        check(row[2:] == [0, address, size * 8, "prior", initial])

    outer_allocated = mode not in ("read_failure", "read_nested_failure")
    nested_count = int(mode in ("nested_symbolize", "read_nested", "read_nested_failure",
                                "write_nested", "write_nested_failure"))
    expected_variable_id = pre + int(mode == "read_nested")
    next_ids = one("next-ids")
    check(next_ids[2] == pre + int(outer_allocated) + nested_count)
    check(next_ids[1] >= before_expressions)
    writes = found("write")
    outer_writes = [row for row in writes if row[2] == 0]
    should_write = outer_allocated and mode != "read_grow"
    check(len(outer_writes) == int(should_write))
    if should_write:
        write = outer_writes[0]
        check(write[3:] == [address, size, captured])
        index = rows.index(write)
        state = rows[index + 1]
        check(state[0] == "write-state" and state[1] == initial)
        check(expected_variable_id in state[3])
        variables = []
        for row in rows[index + 2:]:
            if row[0] != "write-variable":
                break
            variables.append(row)
        outer = [row for row in variables if row[1] == expected_variable_id]
        check(len(outer) == 1)
        check(outer[0][2:] == [0, address, size * 8, "outer 雪", captured])
        if mode != "read_nested":
            check(state[2] == list(range(before_expressions)))
    if mode in ("write_nested", "write_nested_failure"):
        check(len(writes) == 1)
    elif mode in ("nested_symbolize", "read_nested"):
        check(len(writes) == 2)
    elif mode == "read_nested_failure":
        check(len(writes) == 1 and writes[0][2] == 1)
    else:
        check(len(writes) == int(should_write))

    errors = found("error")
    check(len(errors) <= 1)
    fixed_errors = {
        "symbolic_failure": "memory symbolization symbolic failure",
        "null_return": NULL_ERROR,
        "read_failure": "memory symbolization read failure",
        "read_nested_failure": "memory symbolization read failure",
        "write_failure": "memory symbolization write failure",
        "write_nested_failure": "memory symbolization write failure",
        "read_grow": VALUE_ERROR,
    }
    if mode in fixed_errors:
        check(errors == [["error", fixed_errors[mode]]])
    elif mode not in ("replace", "wrong_width", "late_failure"):
        check(not errors)
    if mode == "late_failure":
        check(errors in ([], [["error", "memory symbolization late failure"]]))

    if mode in ("read_failure", "read_nested_failure"):
        check(one("retry-read")[1] == initial)
    if mode in ("write_failure", "write_nested_failure"):
        check(one("retry-write") == ["retry-write", 3])
    if mode == "variable_mutation":
        check(one("variable-mutated")[1:] == [pre, 0, address, size * 8, "outer 雪", 1])

    results = found("result")
    check(len(results) == int(not errors))
    if results:
        result = results[0]
        check(result[1:6] == [expected_variable_id, 0, address, size * 8, "outer 雪"])
        value = 1 if mode == "variable_mutation" else captured
        if mode in ("replace", "wrong_width") and size == 1 and request["storage"] != "aligned":
            value = DEAD_VALUE
        check(result[6] == value)
        check(one("after")[4] == addresses)

    # Finite formula for allocation counts; traversal-dependent late failures stay observed.
    expression_count = None
    ordinary = size + int(aligned) + int(array and not pre)
    if mode in ("plain", "read_retarget", "read_shrink", "variable_mutation"):
        expression_count = ordinary
    elif mode == "nested_volatile":
        expression_count = ordinary + 1
    elif mode in ("read_nested", "write_nested"):
        expression_count = 2 * size + 2 * int(aligned) + int(array and not pre)
    elif mode == "nested_symbolize":
        expression_count = 2 * size + 2 * int(aligned) + 2 * int(array and not pre)
    elif mode == "read_nested_failure":
        expression_count = ordinary
    elif mode == "write_nested_failure":
        expression_count = ordinary + int(array) * size
    elif mode == "write_failure":
        expression_count = int(array) * ordinary
    elif mode in ("read_failure", "read_grow"):
        expression_count = 0
    elif mode == "null_return":
        expression_count = 1
    elif mode == "symbolic_failure":
        expression_count = 2
    elif mode in ("replace", "wrong_width") and not array:
        expression_count = ordinary
    if expression_count is not None:
        check(next_ids[1] == before_expressions + expression_count)

    for row in found("owner"):
        check(row[1] in addresses)
        check(row[3] == 0)
        check(row[8:11] == [row[1], 1, "Byte reference"])
    for row in (one("after"), one("released")):
        for values in row[2:]:
            check(values == sorted(set(values)))
    return checks
