"""Generate finite instruction-store witnesses and independently check observable contracts."""

from itertools import product
import json

ARCHES = ("arm32", "aarch64")
OPERATIONS = ("direct", "wrapper")
STORAGE = ("bitvector", "aligned", "array", "array_aligned")
NULL_ERROR = "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."


def workloads():
    """Yield size boundaries, targeted allocation stages and cross-kind callback witnesses."""
    base = dict(arch="arm32", operation="direct", target="word", storage="bitvector",
                mode="plain", optimized=0, prepopulate=0, stage=0, symbolic=0)
    for arch, operation, target, storage, optimized, prepopulate in product(
        ARCHES, OPERATIONS, ("byte", "word", "wide", "wrapping"), STORAGE, range(2), range(2)
    ):
        yield base | dict(arch=arch, operation=operation, target=target, storage=storage,
                          optimized=optimized, prepopulate=prepopulate)
    for arch, operation, storage, mode, stage, optimized, prepopulate in product(
        ARCHES, OPERATIONS, STORAGE,
        ("replace", "wrong_width", "null_return", "symbolic_failure", "nested_volatile",
         "nested_memory", "dropped_nested", "metadata", "remove_owner", "array_width"),
        range(5), range(2), range(2)
    ):
        yield base | dict(arch=arch, operation=operation, storage=storage, mode=mode,
                          stage=stage, optimized=optimized, prepopulate=prepopulate)
    for arch, operation, storage, mode, optimized, prepopulate, symbolic in product(
        ARCHES, OPERATIONS, STORAGE,
        ("read_failure", "read_nested", "read_nested_failure", "write_failure",
         "write_nested", "write_mutation", "only_symbolized", "symbolic_store",
         "extension", "bad_lea", "narrow_input", "large_fit", "large_overflow"),
        range(2), range(2), range(2)
    ):
        yield base | dict(arch=arch, operation=operation, storage=storage, mode=mode,
                          optimized=optimized, prepopulate=prepopulate, symbolic=symbolic)


def canonical(request):
    """Return stable JSON request text, preserving exact integer tokens."""
    return json.dumps(request, sort_keys=True, separators=(",", ":"))


def invalid_requests():
    """Yield malformed requests, strict-token failures and invalid decoded selectors."""
    base = next(workloads())
    yield from ("", "{", "null", "true", "[]", "0", '"text"', "NaN")
    for key in base:
        yield canonical({name: value for name, value in base.items() if name != key})
        for value in (None, [], {}, True, -1, 2.5, "unknown", "\ud800"):
            yield canonical(base | {key: value})
    yield canonical(base | {"extra": 0})
    for key in ("optimized", "prepopulate", "stage", "symbolic"):
        for token in ("0.0", "0e0", "false", "1e9999"):
            yield canonical(base).replace(f'"{key}":0', f'"{key}":{token}')
    yield canonical(base | {"target": "wide", "mode": "large_fit"})
    yield canonical(base | {"target": "wide", "mode": "large_overflow"})


def validate(request, rows):
    """Check explicit finite ID, effect, failure, value and lifetime invariants.

    Unchecked AST kinds, traversal details and owner metadata remain native
    regression evidence; only assertions in this function are independent.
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
    n = {"byte": 1, "word": 4, "wide": 64, "wrapping": 4}[request["target"]]
    at = (1 << 64) - 2 if request["target"] == "wrapping" else 0x1000
    storage, mode, pre = (request[key] for key in ("storage", "mode", "prepopulate"))
    array = storage in ("array", "array_aligned")
    aligned = storage == "aligned"
    prefix = int(aligned or array and not pre)
    selected = (0, prefix, prefix + n // 2, prefix + n - 1, prefix + n)[request["stage"]]
    p = pre * (n + 1 + int(aligned or array))
    prior_attachments = list(range(int(aligned), p))
    before = one("before")
    initial = [0x70 + i % 16 for i in range(n)] if not pre else [17] + [0] * (n - 1)
    check(before[1] == initial)
    check(before[3] == list(range(p)))
    check(before[4:] == [3 * pre, pre, len(prior_attachments)])
    check(one("request")[1:3] == [at, n])
    check(one("request")[6] == selected)
    check(found("cell-address") == [["cell-address", i, (at + i) % (1 << 64)] for i in range(n)])
    # These labels bracket every successful implicit read and raw memory write.
    outer_reads = [row for row in found("read") if row[1] == 0]
    outer_writes = [row for row in found("write") if row[1] == 0]
    names = ["r3", "r1", "r2"] if request["arch"] == "arm32" else ["x3", "x1", "x2"]
    check([row[2] for row in outer_reads] == names[:len(outer_reads)])
    check(len(outer_writes) <= 1)
    if outer_writes:
        check(len(outer_reads) == 3)
        check(outer_writes[0][2:4] == [at, n])
        write_index = rows.index(outer_writes[0])
        write_state = rows[write_index + 1]
        check(write_state[0] == "write-state")
        check(write_state[4] == 3 * (pre + 1))
        check(write_state[5] == pre + 1 + int(mode == "nested_memory" and request["stage"] != 4))
        check(write_state[1] == initial)
    after = one("after")
    check(after[4] <= 3 * (pre + 1) and after[5] <= pre + 2)
    errors = found("error")
    check(bool(errors) != bool(found("result")))
    if mode in ("null_return", "symbolic_failure"):
        check(errors == [["error", NULL_ERROR if mode == "null_return" else "memory allocation symbolic failure"]])
        check(len(found("trigger")) == 1)
        check(not found("result"))
        # Final-original failure happens after the physical write and explicit effect.
        if request["stage"] == 4:
            check(len(outer_writes) == 1)
            check(after[1] == [1 + i % 16 for i in range(n)])
        else:
            check(not outer_reads and not outer_writes)
            check(after[1] == initial)
        completed = min(n, max(0, selected - prefix))
        expected_owners = before[2].copy()
        for k in range(completed):
            expected_owners[n - 1 - k] = p + prefix + k
        check(after[2] == expected_owners)
        nested = int(mode == "symbolic_failure")
        check(one("next-id") == ["next-id", p + selected + 1 + nested])
        check([row[1] for row in found("attached")] == prior_attachments + ([p + selected + 1] if nested else []))
    if mode in ("read_failure", "read_nested_failure"):
        check(errors == [["error", "memory allocation read failure"]])
        check(len(outer_reads) == 1 and not outer_writes)
        check(after[4:6] == [3 * pre, pre])
        check(found("retry-read") == [["retry-read", 4096]])
        check(after[1] == initial)
    if mode == "write_failure":
        check(errors == [["error", "memory allocation write failure"]])
        check(after[1] == initial)
        check(found("retry-write") == [["retry-write", 3]])
        check(len(outer_reads) == 3 and len(outer_writes) == 1)
    if mode == "large_overflow":
        cpu = "Arm32Cpu" if request["arch"] == "arm32" else "AArch64Cpu"
        check(errors == [["error", cpu + "::setConcreteMemoryValue(): You cannot set this concrete value (too big) to this memory access."]])
        check(len(outer_reads) == 3 and not outer_writes)
        check(after[1] == initial)
        check(after[4:6] == [3 * (pre + 1), pre + 1])
    if mode == "narrow_input":
        check(bool(errors) and not outer_reads and not outer_writes)
        check(after[1:3] == before[1:3] and after[4:] == before[4:])
        check(one("next-id")[1] == p + int(aligned))
    if mode == "bad_lea" and array and not request["optimized"]:
        check(bool(errors) and not outer_reads and not outer_writes)
        check(after == ["after", *before[1:]])
        check(one("next-id")[1] == p)
    if mode in ("plain", "metadata", "dropped_nested", "read_nested", "write_nested",
                "write_mutation", "only_symbolized", "symbolic_store", "extension", "large_fit") or mode == "bad_lea" and (not array or request["optimized"]):
        check(not errors)
        check(len(outer_reads) == 3 and len(outer_writes) == 1)
        expected_physical = [7] + [0] * (n - 1) if mode == "extension" else [1 + i % 16 for i in range(n)]
        check(after[1] == expected_physical)
        check(one("result")[1] == found("attached")[-1][1])
    if mode == "write_mutation":
        check(found("mutated-source") == [["mutated-source", 1]])
        check(outer_writes[0][-1] == sum((1 + i % 16) << (8 * i) for i in range(n)))
        check(one("result")[10] == 1)
    if mode == "nested_volatile":
        nested_id = p + selected + 1
        last = prefix + n
        next_id = p + last + 2
        start = p + int(aligned) + int(aligned and selected == 0)
        expected = prior_attachments + [nested_id] + list(range(start, next_id))
        check([row[1] for row in found("attached")] == expected)
        check(one("next-id") == ["next-id", next_id])
        check(one("result")[1] == expected[-1])
        check(after[2] == [p + prefix + n - 1 - i + int(selected < prefix + n - 1 - i) for i in range(n)])
        # The aligned branch resets its sweep after the callback's nested ID.
        check(expected.count(nested_id) == (1 if aligned and selected == 0 else 2))
    # Derive the entire ordinary ID/owner/attachment layout without querying native IDs.
    if mode in ("plain", "metadata", "only_symbolized", "symbolic_store", "large_fit") or mode == "bad_lea" and (not array or request["optimized"]):
        final = p + prefix + n
        check(after[2] == [p + prefix + n - 1 - i for i in range(n)])
        check(one("next-id") == ["next-id", final + 1])
        check([row[1] for row in found("attached")] == prior_attachments + list(range(p + int(aligned), final + 1)))
        check(one("result")[1:6] == [final, 0, at, n, "Original memory access - outer memory"])
        excluded = {0} if pre and aligned else set()
        if aligned and mode == "only_symbolized" and not request["symbolic"]:
            excluded.add(p)
        check(after[3] == [i for i in range(final + 1) if i not in excluded])
        new_rows = found("attached")[len(prior_attachments):]
        address = 0x500 if mode == "metadata" else 0x400
        text = "0x500: callback memory allocation" if mode == "metadata" else "0x400: memory allocation"
        check(all(row[6:8] == [address, text] for row in new_rows))
    # Removal during a later byte must retain precisely the preceding bitvector
    # expression local until its allocation succeeds, even with no owning slots.
    if mode == "remove_owner" and not array and request["stage"] in (2, 3, 4):
        removed = one("removed-state")
        check(removed[2] == [-1] * n)
        completed = selected - int(aligned)
        previous = p + int(aligned) + completed - 1
        if completed:
            check(previous in removed[3])
        if not pre:
            check(removed[3] == ([previous] if completed else []))
        if request["stage"] == 4:
            check(previous not in after[3])
    return checks
