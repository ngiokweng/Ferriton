"""Generate finite range witnesses and check independently derived contract fields."""

from itertools import product
import json

ARCHES = ("arm32", "aarch64")
LENGTHS = ("empty", "byte", "three", "eight", "sixty_five")
SIZES = (0, 1, 3, 8, 65)
STORAGE = ("bitvector", "aligned", "array", "array_aligned")
MODES = ("plain", "read_failure", "write_failure", "symbolic_failure", "replace",
         "wrong_width", "null_return", "nested_read", "nested_write", "nested_symbolic",
         "read_retarget", "read_expand", "write_mutation")
VALUE_ERROR = "SymbolicEngine::setConcreteVariableValue(): Can not set this value (too big) to this symbolic variable."
NULL_ERROR = "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."


def workloads():
    """Yield a length boundary matrix, three-byte callback matrix and unconfigured Contexts."""
    for arch, length, storage, optimized, prepopulate, wrapping in product(
        ARCHES, LENGTHS, STORAGE, range(2), range(2), range(2)
    ):
        yield dict(arch=arch, length=length, storage=storage, mode="plain",
                   optimized=optimized, prepopulate=prepopulate, position=0, wrapping=wrapping)
    for arch, storage, mode, optimized, prepopulate, position, wrapping in product(
        ARCHES, STORAGE, MODES[1:], range(2), range(2), range(3), range(2)
    ):
        yield dict(arch=arch, length="three", storage=storage, mode=mode,
                   optimized=optimized, prepopulate=prepopulate, position=position, wrapping=wrapping)
    for length in LENGTHS[:2]:
        yield dict(arch="unconfigured", length=length, storage="bitvector", mode="plain",
                   optimized=0, prepopulate=0, position=0, wrapping=0)


def canonical(request):
    """Return deterministic JSON text for an input mapping."""
    return json.dumps(request, sort_keys=True, separators=(",", ":"))


def invalid_requests():
    """Yield distinct malformed requests and strict-token/selector boundary cases."""
    base = next(workloads())
    yield from ("", "{", "null", "true", "[]", "0", '"text"', "NaN")
    for key in base:
        yield canonical({name: value for name, value in base.items() if name != key})
        for value in (None, [], {}, True, -1, 2.5, "unknown", "\ud800"):
            yield canonical(base | {key: value})
    yield canonical(base | {"extra": 0})
    for key in ("optimized", "prepopulate", "position", "wrapping"):
        for token in ("0.0", "0e0", "false", "1e9999"):
            yield canonical(base).replace(f'"{key}":0', f'"{key}":{token}')
    yield canonical(base | {"arch": "unconfigured", "length": "three"})
    yield canonical(base | {"arch": "unconfigured", "optimized": 1})


def validate(request, rows):
    """Check range order, values, publication, prefix failures and independently consumed IDs.

    Only explicit assertions here are an independent model. AST visit sequences,
    unchecked owner roots and weak memberships remain native regression evidence.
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

    if request["arch"] == "unconfigured":
        check(rows == [["error", "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first."]])
        return checks
    n = SIZES[LENGTHS.index(request["length"])]
    at = (1 << 64) - 2 if request["wrapping"] else 0x1000
    addresses = [(at + i) % (1 << 64) for i in range(n)]
    initial = [0x30 + i % 16 for i in range(n)]
    position = request["position"]
    selected = 0 if position == 0 else n // 2 if position == 1 else max(n - 1, 0)
    mode, pre = request["mode"], request["prepopulate"]
    array = request["storage"] in ("array", "array_aligned")
    aligned = request["storage"] == "aligned"
    prior_exprs = pre * (n + int(n > 0) if array else n * (1 + aligned))
    check(not found("fixture-error"))
    check(one("target") == ["target", at, n, selected])
    check(one("before") == ["before", initial, list(range(prior_exprs)),
                            list(range(pre * n)), sorted(addresses) if pre else []])
    errors = found("error")
    attempted = n
    if mode in ("replace", "wrong_width") and array:
        missing_array = not pre and selected == 0
        fails = missing_array or selected < n - 1
        check(bool(errors) == fails)
        if fails:
            check(errors == [["error", "triton::ast::getIndexSize(): The given node is not an array."]])
            attempted = selected + 1 if missing_array else selected + 2
    failure_modes = {"read_failure": "area read failure", "write_failure": "area write failure",
                     "symbolic_failure": "area symbolic failure", "null_return": NULL_ERROR,
                     "read_expand": VALUE_ERROR}
    if mode in failure_modes:
        check(errors == [["error", failure_modes[mode]]])
        check(not found("success"))
    elif mode in ("plain", "nested_read", "nested_write", "nested_symbolic", "read_retarget", "write_mutation"):
        check(not errors and found("success") == [["success"]])
    operation = rows[:rows.index(one("counts"))]
    outer_reads = [row for row in operation if row[0] == "read" and row[2] == 0]
    if mode in failure_modes:
        attempted = selected + 1
    check([row[3:] for row in outer_reads] == [[addresses[i], 1] for i in range(attempted)])
    outer_writes = [row for row in operation if row[0] == "write" and row[2] == 0]
    written = attempted - int(mode in ("read_failure", "read_expand"))
    check([row[3:5] for row in outer_writes] == [[addresses[i], 1] for i in range(written)])
    captured = [0x70 if mode == "read_retarget" and i == selected else initial[i] for i in range(written)]
    check([row[5] for row in outer_writes] == captured)
    physical = initial.copy()
    if mode == "read_retarget":
        physical[selected] = 0x70
    check(one("after")[1] == physical)
    if mode in ("read_retarget", "read_expand"):
        check(found("retarget") == [["retarget", 0x4000, 2 if mode == "read_expand" else 1]])
    for row in found("write-variable"):
        # Prior aliases are deliberate fixture seeds; the range cannot set a new alias.
        check(row[2] == 0 and row[4] == 8 and row[5] in ("", "prior"))
    next_variable = pre * n + attempted - int(mode == "read_failure")
    if mode in ("nested_read", "nested_write", "nested_symbolic"):
        next_variable += 2
    check(one("next-ids")[2] == next_variable)
    if mode == "read_failure":
        check(found("retry-read") == [["retry-read", 0, initial[0]]])
    if mode == "write_failure":
        check(found("retry-write") == [["retry-write", 0, 3]])
    if mode == "write_mutation":
        check(found("mutated") == [["mutated", pre * n + selected]])
    # These cases have no expression-root replacement: calculate owner IDs and
    # consumed reservations independently from the native registry observations.
    if mode in ("plain", "read_failure", "write_failure", "symbolic_failure", "null_return", "read_expand", "read_retarget", "write_mutation"):
        completed = selected if errors else n
        allocations = completed * (1 + aligned)
        if array and completed and not pre:
            allocations += 1
        if mode in ("symbolic_failure", "null_return"):
            allocations += 1
        check(one("next-ids")[1] == prior_exprs + allocations)
        owners = {row[1]: row for row in found("owner")}
        check(set(owners) == set(addresses[:completed]) | (set(addresses) if pre else set()))
        for i in range(completed):
            owner = owners[addresses[i]]
            expected_id = prior_exprs + i * (1 + aligned) + int(aligned) + int(array and not pre)
            check(owner[2] == expected_id)
            check(owner[3] == 0 and owner[8:] == [addresses[i], 1, "Byte reference"])
        if mode == "plain" and not array:
            check(one("after")[3] == list(range(pre * n, pre * n + n)))
    return checks
