"""Generate repeatable allocation scenarios and independently check core invariants."""

from itertools import product
import json

ARCHES = ("arm32", "aarch64")
OPERATIONS = ("direct", "instruction")
MODES = ("plain", "nested", "reserved", "failure", "zero_extend", "sign_extend", "null", "missing_engine", "metadata")
INVALID = '"invalid request"'
RESERVED = "SymbolicEngine::getSymbolicExpression(): symbolic expression id not found"
CALLBACK_FAILURE = "allocation callback failure"
NULL_ERROR = "SymbolicSimplification::simplify(): node cannot be null."
ENGINE_ERROR = "Context::checkSymbolic(): Symbolic engine is undefined, you should define an architecture first."


def workloads():
    """Yield the bounded architecture, operation, and callback-mode matrix."""
    for arch, operation, mode, prepopulate in product(ARCHES, OPERATIONS, MODES, range(2)):
        yield {"arch": arch, "operation": operation, "mode": mode, "prepopulate": prepopulate}


def invalid_requests():
    """Yield malformed JSON and invalid selectors without entering native code."""
    base = {"arch": "arm32", "operation": "direct", "mode": "plain", "prepopulate": 0}
    yield from ("", "{", "null", "true", "[]", "0", '"text"', "NaN")
    for key in base:
        yield json.dumps({name: value for name, value in base.items() if name != key})
    yield json.dumps(base | {"extra": 0})
    for key, values in (("arch", (None, [], {}, 1, True, "unknown", "ARM32", "\ud800")),
                        ("operation", (None, [], {}, 1, True, "unknown", "DIRECT")),
                        ("mode", (None, [], {}, 9, -1, 1.0, True)),
                        ("prepopulate", (None, [], {}, 2, -1, 1.0, True))):
        for value in values:
            yield json.dumps(base | {key: value})


def validate(request, rows):
    """Check ID, publication, callback, and attachment invariants independently."""
    def found(label):
        return [row for row in rows if row[0] == label]

    def one(label):
        values = found(label)
        assert len(values) == 1, (request, label, rows)
        return values[0]

    assert isinstance(rows, list) and rows and not found("fixture-error"), (request, rows)
    mode = request["mode"]
    operation = request["operation"]
    first = request["prepopulate"]
    if mode == "missing_engine":
        assert one("error")[1] == ENGINE_ERROR and one("next-id")[1] == -1, (request, rows)
        return len(rows)
    if mode == "null":
        assert one("error")[1] == NULL_ERROR and one("next-id")[1] == first + 1, (request, rows)
        assert not found("visit") and not found("result"), (request, rows)
        return len(rows)
    if mode == "metadata":
        assert not found("nested-result") and one("result")[1] == first, (request, rows)
        if operation == "instruction":
            outer = [row for row in found("attached") if row[1] == first]
            assert len(outer) == 1 and outer[0][4] == 0x500, (request, rows)
            assert outer[0][5] == "0x500: callback allocation", (request, rows)
        return len(rows)
    optimized = mode in ("zero_extend", "sign_extend")
    nested = mode in ("nested", "reserved", "failure")
    assert one("start")[1] == first, (request, rows)
    visits = found("visit")
    expected_visits = 2 if nested else 1
    if optimized:
        expected_visits += 2  # The extension and its rewritten Reference are visited.
    assert len(visits) == expected_visits, (request, rows)
    if mode == "reserved":
        assert one("lookup-error")[1] == RESERVED, (request, rows)
    else:
        assert not found("lookup-error"), (request, rows)

    next_id = one("next-id")[1]
    live = [row[1] for row in found("live")]
    assert live == sorted(set(live)), (request, rows)
    if mode == "failure":
        assert one("error")[1] == CALLBACK_FAILURE, (request, rows)
        assert next_id == first + 2 + int(optimized), (request, rows)
        assert first + int(optimized) not in live, (request, rows)
        if operation == "instruction":
            attached = [row[1] for row in found("attached")]
            assert attached == (([0] if first else []) + [first + 1]), (request, rows)
        if operation == "direct":
            assert one("nested-live")[1] is False, (request, rows)
        return len(rows)

    assert not found("error"), (request, rows)
    result = one("result")
    result_id = first + int(optimized)
    if operation == "instruction" and nested:
        result_id = first + 1 + int(optimized)
    assert result[1] == result_id, (request, rows)
    assert next_id == first + 1 + int(nested) + int(optimized), (request, rows)
    if operation == "instruction":
        attached = [row[1] for row in found("attached")]
        if nested:
            expected = ([0] if first else []) + [first + 1] + list(range(first, next_id))
            assert attached == expected, (request, rows)
        else:
            assert attached == ([0] if first else []) + list(range(first, next_id)), (request, rows)
        assert one("returned")[1] == attached[-1], (request, rows)
    if nested:
        assert one("nested-live")[1] is (operation == "instruction"), (request, rows)
    return len(rows)


def canonical(request):
    """Serialize a scenario without reordering its semantic fields."""
    return json.dumps(request, separators=(",", ":"), ensure_ascii=True)
