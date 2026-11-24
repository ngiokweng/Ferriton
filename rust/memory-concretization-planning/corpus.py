"""Generate finite concretization witnesses and derive explicit observable invariants."""

from itertools import product
import json

ARCHES = ("arm32", "aarch64")
OPERATIONS = ("address", "access", "write_byte", "write_access", "write_vector", "write_pointer")
STORAGE = ("bitvector", "aligned", "array", "array_aligned")
NULL_ERROR = "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."


def workloads():
    """Yield size/storage boundaries, replacement stages, failures and bounded reentry."""
    base = dict(arch="arm32", operation="address", target="word", storage="bitvector",
                mode="plain", optimized=0, prepopulate=0, stage=0, enabled=0)
    for arch, operation, target, storage, optimized, prepopulate, enabled in product(
        ARCHES, OPERATIONS, ("byte", "word", "wide", "wrapping", "empty"),
        STORAGE, range(2), range(2), range(2)
    ):
        if target == "empty" and operation not in ("write_vector", "write_pointer"):
            continue
        yield base | dict(arch=arch, operation=operation, target=target, storage=storage,
                          optimized=optimized, prepopulate=prepopulate, enabled=enabled)
    for arch, operation, storage, mode, stage, prepopulate in product(
        ARCHES, OPERATIONS, STORAGE,
        ("scalar", "array_width", "null_return", "symbolic_failure", "nested_retained",
         "nested_dropped", "nested_concretize", "clear", "read_failure", "read_operand",
         "read_nested", "write_failure", "write_nested", "extension", "later_byte", "only_symbolized",
         "read_lea", "read_lea_failure", "nested_failure"),
        range(3), range(2)
    ):
        yield base | dict(arch=arch, operation=operation, storage=storage, mode=mode,
                          stage=stage, prepopulate=prepopulate, enabled=1,
                          optimized=int(mode == "extension"))


def canonical(request):
    """Return stable request JSON while retaining integer tokens."""
    return json.dumps(request, sort_keys=True, separators=(",", ":"))


def invalid_requests():
    """Yield malformed JSON, exact-key failures, bad selectors and strict-token traps."""
    base = next(workloads())
    yield from ("", "{", "null", "true", "[]", "0", '"text"', "NaN")
    for key in base:
        yield canonical({name: value for name, value in base.items() if name != key})
        for value in (None, [], {}, True, -1, 2.5, "unknown", "\ud800"):
            yield canonical(base | {key: value})
    yield canonical(base | {"extra": 0})
    for key in ("optimized", "prepopulate", "stage", "enabled"):
        for token in ("0.0", "0e0", "false", "1e9999"):
            yield canonical(base).replace(f'"{key}":0', f'"{key}":{token}')
    for operation in OPERATIONS[:4]:
        yield canonical(base | {"target": "empty", "operation": operation})


def validate(request, rows):
    """Derive explicit finite ordering, IDs, owner prefixes and value assertions.

    Unasserted rows, graph traversal and arbitrary callback combinations remain
    exact native regression evidence rather than an independently derived model.
    """
    checks = 0

    def check(condition):
        nonlocal checks
        checks += 1
        assert condition, (request, rows)

    def found(label):
        return [row for row in rows if row[0] == label]

    def one(label):
        values = found(label)
        check(len(values) == 1)
        return values[0]

    check(isinstance(rows, list) and bool(rows) and not found("fixture-error"))
    n = {"byte": 1, "word": 4, "wide": 64, "wrapping": 4, "empty": 0}[request["target"]]
    at = (1 << 64) - 2 if request["target"] == "wrapping" else 0x1000
    array = request["storage"] in ("array", "array_aligned")
    aligned = request["storage"] == "aligned"
    pre = bool(request["prepopulate"] and n)
    initial = [0x20 + i % 16 for i in range(n)]
    p = (n + 1 + int(array)) if pre else 0
    owners = [p - i - 1 for i in range(n)] if pre else [-1] * n
    before = one("before")
    check(before == ["before", initial, owners, list(range(p)), p,
                     p - 1 if pre and array else -1, [[at, n, 0]] if pre and aligned else []])
    selected = 0 if request["stage"] == 0 else int(array and not pre) if request["stage"] == 1 else n // 2
    check(one("request") == ["request", at, n, selected, request["enabled"]])
    after = one("after")
    check(len(after[1]) == len(after[2]) == n)
    check(all(0 <= value <= 255 for value in after[1]))
    check(after[3] == sorted(set(after[3])))
    check(after[4] >= p)
    mode, operation = request["mode"], request["operation"]
    count = min(n, 1) if operation in ("address", "write_byte") else n
    physical = initial.copy()
    if operation.startswith("write"):
        for i in range(count):
            physical[i] = 0x41 + i % 16
    main = rows[:rows.index(after)]
    reads = [row for row in main if row[0] == "read"]
    writes = [row for row in main if row[0] == "write"]
    outer_reads = [row for row in reads if row[1] == 0]
    outer_writes = [row for row in writes if row[1] == 0]
    allocations = [row for row in main if row[0] == "allocation"]
    check([row[1] for row in allocations] == list(range(len(allocations))))
    if not array:
        check(not reads and not allocations and not any(row[0] == "visit" and row[1] == 0 for row in main))
    if not operation.startswith("write") or not request["enabled"]:
        check(not writes)
    # Every completed physical pass precedes the first synchronization read.
    if outer_reads and outer_writes and mode != "write_failure":
        check(max(rows.index(row) for row in outer_writes) < rows.index(outer_reads[0]))
    plain = mode in ("plain", "read_operand", "only_symbolized", "read_lea")
    failing = mode in ("null_return", "symbolic_failure", "read_failure", "write_failure", "read_lea_failure")
    stable = plain or failing
    if stable:
        prefix = count
        failed = False
        reserved = count + int(not pre) if array and count else 0
        if mode in ("null_return", "symbolic_failure") and array and selected < reserved:
            failed = True
            prefix = max(0, selected - int(not pre))
            reserved = selected + 1
            expected_error = NULL_ERROR if mode == "null_return" else "concretization symbolic failure"
            check(one("error")[1] == expected_error)
        if mode in ("read_failure", "read_lea_failure") and array and selected < count:
            failed = True
            prefix = selected
            reserved = prefix + int(not pre and prefix > 0)
            check(one("error")[1] == ("concretization read failure" if mode == "read_failure" else "concretization LEA failure"))
        expected_writes = count if operation in ("write_vector", "write_pointer") else int(operation.startswith("write") and n > 0)
        if mode == "write_failure" and request["enabled"] and selected < expected_writes:
            failed = True
            prefix = reserved = 0
            if operation in ("write_vector", "write_pointer"):
                physical = [0x41 + i % 16 if i < selected else initial[i] for i in range(n)]
            else:
                physical = initial.copy()
            check(one("error")[1] == "concretization write failure")
        check(bool(found("error")) == failed)
        check(bool(found("ok")) != failed)
        check(after[1] == physical)
        check(after[2] == [-1] * prefix + owners[prefix:])
        check(after[4] == p + reserved)
        if array:
            successful_stores = prefix
            lazy_success = not pre and bool(allocations) and not (mode in ("null_return", "symbolic_failure") and selected == 0)
            expected_array = p + (int(not pre) + prefix - 1) if prefix else (0 if lazy_success else p - 1 if pre else -1)
            check(after[5] == expected_array)
            # Read errors happen before the selected allocation; allocation errors
            # happen after that byte's GET. No later byte is visited on failure.
            expected_reads = prefix + int(failed and mode != "write_failure")
            check(len(outer_reads) == (expected_reads if failed else count))
            check([row[2:4] for row in outer_reads] == [[(at + i) % (1 << 64), 1] for i in range(len(outer_reads))])
            check(not after[6])
            if plain:
                check(len(allocations) == reserved)
                for row, snapshot in zip(outer_reads, found("read-state")):
                    check(snapshot[1] == physical)
                check(found("select") == [["select", i, physical[i] if i < count or pre else 0] for i in range(n)])
        else:
            check(after[5] == -1)
            check(after[6] == ([] if prefix else before[6]))
        if mode in ("read_failure", "read_lea_failure") and failed:
            check(one("retry-read")[1] == physical[0])
            check(one("retry-state")[1:] == after[1:])
    if mode == "read_operand" and array and selected < count:
        check(one("mutated-read")[1:] == [0x3000, 2])
    if mode == "later_byte" and array and selected < count:
        check(after[1][-1] == 0xd2)
        selected_values = {row[1]: row[2] for row in found("select")}
        if count == n:
            check(selected_values[n - 1] == 0xd2)
    if array and mode in ("scalar", "extension", "array_width"):
        total = count + int(not pre)
        if selected < total:
            lazy = not pre and selected == 0
            completed = 0 if lazy else selected - int(not pre) + 1
            if mode in ("scalar", "extension"):
                failed = lazy or completed < count
                check(bool(found("error")) == failed)
                check(after[2] == [-1] * completed + owners[completed:])
                check(after[4] == p + selected + 1)
                check(after[5] == p + selected)
                check(len(outer_reads) == completed + int(failed))
                check(not found("select"))
                if not pre:
                    # The discarded STORE's local reference keeps the preceding
                    # array alive during callbacks, then expires after the byte.
                    check(after[3] == [p + selected])
            else:
                check(not found("error") and bool(found("ok")))
                check(after[2] == [-1] * count + owners[count:])
                check(after[4] == p + total)
                check(after[5] == p + total - 1)
                values = {row[1]: row[2] for row in found("select")}
                first_stored = 0 if lazy else completed
                for i in range(n):
                    check(values[i] == (physical[i] if first_stored <= i < count else 0))
                if not pre:
                    check(after[3] == list(range(p + selected, p + total)))
        check(after[1] == physical)
    if mode in ("read_lea", "read_lea_failure") and array and selected < count:
        check(len(found("register-read")) == 1)
        check(found("register-read")[0][1] == ("r1" if request["arch"] == "arm32" else "x1"))
    if array and mode in ("nested_retained", "nested_dropped"):
        total = count + int(not pre)
        nested = selected < total
        check(not found("error") and bool(found("ok")))
        check(after[2] == [-1] * count + owners[count:])
        check(after[4] == p + total + int(nested))
        check(len(found("nested")) == int(nested))
        if nested:
            nested_id = p + selected + 1
            check(found("nested")[0] == ["nested", nested_id, mode == "nested_retained"])
            check((nested_id in after[3]) == (mode == "nested_retained"))
    # A final observation uses a public engine copy and does not allocate probes.
    check(one("next-id")[1] == (one("retry-state")[4] if found("retry-state") else after[4]))
    return checks
