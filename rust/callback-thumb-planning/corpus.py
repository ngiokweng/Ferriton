"""Independent source-derived state model for native scoped Thumb controls."""

import itertools
import json

ARCHES = ("arm32", "aarch64", "unconfigured")
KINDS = ("memory_read", "register_read", "memory_write", "register_write", "symbolic")
NO_ARCH = "Context::checkArchitecture(): You must define an architecture."
NULL_ERROR = "Callbacks::processCallbacks(SYMBOLIC_SIMPLIFICATION): You cannot return a nullptr node."


def canonical(request):
    """Return deterministic compact JSON for a request mapping."""
    return json.dumps(request, sort_keys=True, separators=(",", ":"))


def workloads():
    """Yield no-op targets, mutations, errors, nested dispatch, PC writes and real LEAs."""
    for arch, kind, initial, target, repeats, position, failure, nesting, odd, lea in itertools.product(
            ARCHES, KINDS, (0, 1), (0, 1), (1, 2), (0, 1), range(3), range(3), (0, 1), range(3)):
        if failure == 2 and kind != "symbolic" or arch == "unconfigured" and kind != "symbolic":
            continue
        if odd and kind != "register_write" or repeats == 2 and nesting:
            continue
        if lea and (kind != "memory_read" or nesting or arch == "unconfigured"):
            continue
        yield dict(arch=arch, kind=kind, initial=initial, target=target, repeats=repeats,
                   position=position, failure=failure, nesting=nesting, odd=odd, lea=lea)


def expected(request):
    """Derive every complete event/state row without reading native or Rust observations."""
    configured, arm32 = request["arch"] != "unconfigured", request["arch"] == "arm32"
    thumb = int(arm32 and request["initial"])
    physical = [19, 23, 48, 0, 0] if configured else []
    suppressed, armed, refresh_fail = [False] * 4, True, False
    result, live, same_lea = [], list(range(10)), 1
    kind = KINDS.index(request["kind"])

    def snapshot(label, status="ok", value="-"):
        result.append(dict(label=label, status=status, value=value, thumb=thumb, same_ast=1, held=7,
                           mask=128, physical=physical.copy(), seeds=[0, 19, 1, 48] if configured else [],
                           taint=[1, 1] if configured else [], next=[2, 2] if configured else [],
                           lea=[27, 27, 27, same_lea] if request["lea"] else [], live=live.copy()))

    def dispatch(current):
        nonlocal armed, refresh_fail, thumb, same_lea
        if current < 4 and suppressed[current]:
            return "ok"
        for slot in (0, 1):
            if current < 4:
                suppressed[current] = True
            result.append(["visit", current, slot, thumb])
            if current == 1 and slot == 0 and refresh_fail:
                refresh_fail = False
                return "thumb refresh failure"
            if armed and current == kind and slot == request["position"]:
                armed = False
                snapshot("before-set")
                for index in range(request["repeats"]):
                    thumb = request["target"] if arm32 else 0
                    snapshot("set" + str(index))
                if request["nesting"]:
                    nested = kind if request["nesting"] == 1 else (1 if kind == 4 else (kind + 1) % 4)
                    operate("nested", nested)
                refresh_fail = request["lea"] == 2
                if request["failure"]:
                    return "thumb callback failure" if request["failure"] == 1 else NULL_ERROR
            if current == 0 and request["lea"]:
                status = dispatch(1)
                if status != "ok":
                    return status
                same_lea = 0
            if current < 4:
                suppressed[current] = False
        return "ok"

    def operate(label, current):
        nonlocal thumb
        if not configured and current != 4:
            snapshot(label, NO_ARCH)
            return
        status, value = dispatch(current), "-"
        if status == "ok":
            if current == 0:
                value = "77" if request["lea"] else "48"
            elif current == 1:
                value = "19"
            elif current == 2:
                physical[3] = 71
            elif current == 3:
                physical[4] = 4096 if arm32 else 4096 + request["odd"]
                if arm32 and request["odd"]:
                    thumb = 1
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
    """Yield malformed requests and exact JSON type/range traps for the strict schema."""
    base = next(workloads())
    candidates = ["", "{", "null", "[]", "true", "0", '"text"']
    for key in base:
        candidates.append(canonical({name: value for name, value in base.items() if name != key}))
        for value in (None, [], {}, True, 0.0, "invalid"):
            candidates.append(canonical(base | {key: value}))
    candidates.append(canonical(base | {"extra": 1}))
    for key, invalid in (("initial", (-1, 2)), ("target", (-1, 2)), ("repeats", (-1, 0, 3)),
                         ("position", (-1, 2)), ("failure", (-1, 3, 2)), ("nesting", (-1, 3)),
                         ("odd", (-1, 2)), ("lea", (-1, 3))):
        for value in invalid:
            candidates.append(canonical(base | {key: value}))
        for token in ("NaN", "Infinity", "-Infinity", "1e9999", "1e0"):
            candidates.append(canonical(base).replace(f'"{key}":{base[key]}', f'"{key}":{token}'))
    candidates.extend((canonical(base | {"arch": "unconfigured"}),
                       canonical(base | {"lea": 1, "nesting": 1}),
                       canonical(base | {"kind": "register_read", "lea": 1})))
    yield from dict.fromkeys(candidates)
