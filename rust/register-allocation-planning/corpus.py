"""Generate register-allocation witnesses and independently derive finite invariants."""

from itertools import product
import json

ARCHES = ("arm32", "aarch64")
OPERATIONS = ("direct", "wrapper")
TARGETS = ("parent", "subregister", "byte", "flag", "immutable")
MODES = ("plain", "replace", "nested_volatile", "nested_register", "symbolic_failure",
         "wrong_width", "metadata", "null_return", "read_failure", "write_failure",
         "dropped_nested", "write_nested", "write_ast_mutation", "read_nested", "read_nested_failure")
WIDTH_ERROR = "SymbolicEngine::assignSymbolicExpressionToRegister(): The size of the symbolic expression is not equal to the target register."
NULL_ERROR = "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."


def workloads():
    """Yield the bounded cross-product, excluding ARM32's absent immutable register."""
    for arch, operation, target, mode, optimized, prepopulate in product(
        ARCHES, OPERATIONS, TARGETS, MODES, range(2), range(2)
    ):
        if arch == "arm32" and target == "immutable":
            continue
        yield dict(arch=arch, operation=operation, target=target, mode=mode,
                   optimized=optimized, prepopulate=prepopulate)


def invalid_requests():
    """Yield malformed JSON, mismatched key sets, and invalid selector types/values."""
    base = next(workloads())
    yield from ("", "{", "null", "true", "[]", "0", '"text"', "NaN")
    for key in base:
        yield json.dumps({name: value for name, value in base.items() if name != key})
        for value in (None, [], {}, True, -1, 2.5, "unknown", "\ud800"):
            yield json.dumps(base | {key: value})
    yield json.dumps(base | {"extra": 0})
    yield json.dumps(base | {"target": "immutable"})
    yield json.dumps(base | {"optimized": 1.0})
    yield json.dumps(base | {"prepopulate": 1.0})


def canonical(request):
    """Serialize a valid domain request with stable keys and separators."""
    return json.dumps(request, sort_keys=True, separators=(",", ":"))


def validate(request, rows):
    """Derive ID, ownership, value, failure and attachment invariants from request fields.

    This finite model checks the fields asserted below. Intermediate AST enum
    values, traversal rows and expression metadata beyond these assertions are
    exact native regression evidence, rather than an independent AST model.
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
    pre = request["prepopulate"]
    mutable = target != "immutable"
    bits = 1 if target == "flag" else 128 if arch == "aarch64" and target == "byte" else 64 if arch == "aarch64" else 32
    width = 8 if target == "byte" else (32 if arch == "aarch64" else 16) if target == "subregister" else bits
    initial = 0 if target in ("flag", "immutable") else 0x12345678
    reads = target == "byte" or (arch == "arm32" and target == "subregister")
    aux = bool(request["optimized"] and arch == "aarch64" and target == "subregister")
    read_nested = reads and mode in ("read_nested", "read_nested_failure")
    read_fail = reads and mode in ("read_failure", "read_nested_failure")
    symbolic_fail = mode in ("symbolic_failure", "null_return") and not read_fail
    wrong = mode == "wrong_width" and not read_fail
    write_fail = mode == "write_failure" and mutable
    success = not (read_fail or symbolic_fail or wrong or write_fail)
    nested = mode in ("nested_volatile", "nested_register", "symbolic_failure", "dropped_nested") and not read_fail
    write_nested = mode == "write_nested" and mutable
    root_id = pre + int(read_nested) + int(aux) + int(nested and aux)
    next_id = (pre + int(read_nested) if read_fail else
               pre + 1 + int(mode == "symbolic_failure") if symbolic_fail else
               pre + int(read_nested) + 1 + int(aux) + int(nested) + int(write_nested))
    check(one("next-id")[1] == next_id)
    check(one("target")[2::2] == [width, bits])
    check(one("target")[5] == mutable)
    check(one("before")[1:] == [-1, initial, 0, pre])
    check(len(found("read")) == int(reads))
    errors = found("error")
    if read_fail:
        expected_error = "register read failure"
    elif mode == "symbolic_failure":
        expected_error = "register symbolic failure"
    elif mode == "null_return":
        expected_error = NULL_ERROR
    elif wrong:
        expected_error = WIDTH_ERROR
    elif write_fail:
        expected_error = "register write failure"
    else:
        expected_error = None
    check(errors == ([["error", expected_error]] if expected_error else []))
    check(bool(found("result")) == success)

    old_kept = (initial & ~((1 << width) - 1)) | 1 if reads else 1
    value = (0 if bits == 1 else 2) if mode == "replace" else old_kept
    # The first callback on the extension's auxiliary changes its child value.
    owner_value = 0 if mode == "write_ast_mutation" and mutable else value
    assigned = not (read_fail or symbolic_fail or wrong)
    owner_id = root_id if assigned and mutable else -1
    after = one("after")
    check(after[1] == owner_id)
    check(after[2] == (initial if not assigned or not mutable or write_fail else value))
    writes = found("write")
    check(len(writes) == (int(assigned and mutable) + int(mode == "nested_register" and mutable)))
    if assigned and mutable:
        check(writes[-1][2] == value)
        check(one("owner")[1] == root_id)
        check(one("owner")[7:] == [bits, owner_value])
        write_states = found("write-state")
        check(write_states[-1][1] == root_id)
        check(write_states[-1][2] == (1 if mode == "nested_register" else initial))
    else:
        check(one("owner") == ["owner", -1])

    attached = ([0] if pre else [])
    live = set(attached)
    if read_nested:
        attached.append(pre)
        live.add(pre)
    if nested and mode != "dropped_nested":
        nested_id = pre + 1
        attached.append(nested_id)
        live.add(nested_id)
    if assigned:
        if mutable:
            live.add(root_id)
        if aux and mode != "write_ast_mutation":
            # The live REGISTER owner, result or attachment keeps its reference child.
            if mutable or success:
                live.add(pre)
        if write_nested:
            attached.append(next_id - 1)
            live.add(next_id - 1)
    if success:
        live.add(root_id)
        attached.extend(sorted(live - ({0} if pre else set())))
        check(one("result")[1] == attached[-1])
    check([row[1] for row in found("attached")] == attached)
    check([row[1] for row in found("live")] == sorted(live))
    written = found("written")
    original = [row for row in written if row[2] is True]
    check(len(original) == int(success))
    if success:
        check(original[0][3:] == [width, 1])
    check(after[3] == len(written))
    check(after[4] == len(attached))
    if mode == "metadata" and success:
        for row in found("attached")[pre:]:
            check(row[5:7] == [0x500, "0x500: callback register allocation"])
    if mode == "read_failure" and reads:
        check(found("retry-read") == [["retry-read", initial]])
    if write_fail:
        check(found("retry-write") == [["retry-write", 0 if bits == 1 else 3]])
    # Every callback snapshot excludes the unpublished reserved outer owner.
    first_visit = next((i for i, row in enumerate(rows) if row[0] == "visit"), None)
    if first_visit is not None and not read_nested:
        check(rows[first_visit + 2][0] == "visible")
        check(rows[first_visit + 2][1:] == [i < pre for i in range(6)])
    return checks
