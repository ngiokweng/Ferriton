"""Independent finite state model for native callback-scoped physical CPU clearing."""

import itertools
import json

ARCHES = ("arm32", "aarch64", "unconfigured")
KINDS = ("memory_read", "register_read", "memory_write", "register_write", "symbolic")
NO_ARCH = "Context::checkArchitecture(): You must define an architecture."
NULL_ERROR = "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."


def canonical(request):
    """Encode request keys deterministically without insignificant whitespace."""
    return json.dumps(request, sort_keys=True, separators=(",", ":"))


def workloads():
    """Yield both ARM targets, callback positions, nested operations, errors and LEA stages."""
    for arch, kind, failure, clears, position, nesting, thumb, lea in itertools.product(
            ARCHES, KINDS, range(3), (1, 2), (0, 1), range(3), (0, 1), range(3)):
        if (failure == 2 and kind != "symbolic") or (arch == "unconfigured" and kind != "symbolic"):
            continue
        if thumb and arch != "arm32" or lea and (kind != "memory_read" or arch == "unconfigured" or nesting):
            continue
        yield dict(arch=arch, kind=kind, failure=failure, clears=clears,
                   position=position, nesting=nesting, thumb=thumb, lea=lea)


def expected(request):
    """Derive every complete ordered row without consulting observer output."""
    configured = request["arch"] != "unconfigured"
    kind = KINDS.index(request["kind"])
    physical = [19, 23, 48, 0, 77] if configured else []
    suppressed, armed, refresh_fail, live = [False] * 4, True, False, list(range(10))
    result, lea_value, lea_address, same_lea = [], 27, 27, 1

    def snapshot(label, status="ok", value="-"):
        result.append(dict(label=label, status=status, value=value, same_ast=1, held=7, mask=128,
                           thumb=request["thumb"], physical=physical.copy(), seeds=[0, 19, 1, 48] if configured else [],
                           taint=[1, 1] if configured else [], next=[2, 2] if configured else [],
                           exclusive=[1] if configured else [],
                           lea=[lea_address, lea_value, 27, same_lea] if request["lea"] else [], live=live.copy()))

    def dispatch(current):
        nonlocal armed, refresh_fail, lea_value, lea_address, same_lea
        if current < 4 and suppressed[current]:
            return "ok"
        for slot in (0, 1):
            if current < 4:
                suppressed[current] = True
            result.append(["visit", current, slot])
            if current == 1 and slot == 0 and refresh_fail:
                refresh_fail = False
                return "clear architecture refresh failure"
            if armed and current == kind and slot == request["position"]:
                armed = False
                for index in range(request["clears"]):
                    if not configured:
                        snapshot("clear" + str(index), NO_ARCH)
                        return NO_ARCH
                    physical[:] = [0] * 5
                    snapshot("clear" + str(index))
                if request["nesting"]:
                    nested = kind if request["nesting"] == 1 else (1 if kind == 4 else (kind + 1) % 4)
                    operate("nested", nested)
                refresh_fail = request["lea"] == 2
                if request["failure"]:
                    return "clear architecture callback failure" if request["failure"] == 1 else NULL_ERROR
            if current == 0 and request["lea"]:
                status = dispatch(1)
                if status != "ok":
                    return status
                # The callback overload uses the header's default force=true.
                lea_value, same_lea = physical[1] + 4, 0
                lea_address = lea_value
            if current < 4:
                suppressed[current] = False
        return "ok"

    def operate(label, current):
        value = "-"
        status = NO_ARCH if not configured and current != 4 else dispatch(current)
        if status == "ok":
            if current == 0:
                value = str((physical[4] if lea_address == 27 else 0) if request["lea"] else physical[2])
            elif current == 1:
                value = str(physical[0])
            elif current == 2:
                physical[3] = 71
            elif current == 3:
                physical[1] = 71
            else:
                value = "7"
        snapshot(label, status, value)

    snapshot("installed")
    operate("outer", kind)
    operate("retry", kind)
    for current in range(5):
        operate("after" + str(current), current)
    live.clear()
    snapshot("released")
    return result


def invalid_requests():
    """Yield strict-type, range and decoded-JSON traps before entering native code."""
    base = next(workloads())
    yield from ("", "{", "null", "[]", "true", "0", '"text"')
    for key in base:
        yield canonical({name: value for name, value in base.items() if name != key})
        for value in (None, [], {}, True, 0.0, "invalid"):
            yield canonical(base | {key: value})
    yield canonical(base | {"extra": 1})
    for key, values in (("failure", (-1, 3, 2)), ("clears", (-1, 0, 3)),
                        ("position", (-1, 2)), ("nesting", (-1, 3)), ("thumb", (-1, 2)), ("lea", (-1, 3))):
        for value in values:
            yield canonical(base | {key: value})
    yield canonical(base | {"arch": "unconfigured"})
    yield canonical(base | {"arch": "aarch64", "thumb": 1})
    yield canonical(base | {"lea": 1, "nesting": 1})
    yield canonical(base | {"kind": "register_read", "lea": 1})
    for key in ("failure", "clears", "position", "nesting", "thumb", "lea"):
        for token in ("NaN", "Infinity", "-Infinity", "1e9999", "1e0"):
            yield canonical(base).replace(f'"{key}":{base[key]}', f'"{key}":{token}')
