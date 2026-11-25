"""Generate finite mutable-filter fixtures and validate their observable transitions."""

from copy import deepcopy
import importlib.util
import itertools
import json
from pathlib import Path

ARCHES = ("arm32", "thumb", "aarch64", "unconfigured")
FIELDS = ("program", "address", "callback", "entry", "filter")
LIMITS = (17, 5, 13, 5, 24)
STARTS = (0x1000, 0, 2**64 - 2, 2**32 - 1, 2**32)
MASK = 2**64 - 1
UNCONFIGURED = "Context::checkArchitecture(): You must define an architecture."
NULL_FILTER = "Architecture::disassembly(): Incorrect filterCallback."

_spec = importlib.util.spec_from_file_location(
    "retained_stop_model", Path(__file__).resolve().parents[1] / "control-flow-disassembly-planning/corpus.py")
STOP = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(STOP)


def canonical(value):
    """Return compact sorted JSON for a fixture request."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def workloads():
    """Yield all program/filter pairs plus selected boundary, callback and entry combinations."""
    values = set(itertools.product(ARCHES, range(17), (0,), (0,), (0,), range(24)))
    values.update(itertools.product(ARCHES[:3], (0, 4, 8), range(1, 5), (0,), (0,), (1, 7, 8, 16, 18)))
    for arch, action, route, mode in itertools.product(ARCHES[:3], range(1, 13), range(3), (0, 1, 3, 5, 11, 13, 14, 19)):
        program = (0, 8, 12, 14)[(action + mode + route) % 4]
        values.add((arch, program, (action + mode) % 2, action, route, mode))
    values.update(itertools.product(ARCHES[:3], (0, 8, 13), (0, 1), (0,), range(3), (14, 15, 16, 19, 23)))
    values.update(itertools.product(("unconfigured",), (0, 4), (0,), (0, 1, 3), range(3), (0, 11, 16)))
    values.update(itertools.product(ARCHES[:3], (0, 8), (0, 1), (0, 1, 3, 6), (3, 4), (1, 11, 14, 19, 23)))
    for row in sorted(values):
        yield dict(zip(("arch", *FIELDS), row))


def invalid_requests():
    """Yield malformed JSON, strict-type, recursive and out-of-domain requests."""
    yield from ("", "null", "[]", "true", "1", '"text"', "{", "NaN", "Infinity", "[" * 1100)
    base = dict(arch="arm32", program=0, address=0, callback=0, entry=0, filter=0)
    for key in base:
        yield canonical({name: value for name, value in base.items() if name != key})
        for value in (None, True, False, "0", [], {}, -1, 0.0, 999999999999999999999):
            yield canonical(base | {key: value})
    for key, value in (("arch", "ARM32"), ("arch", "\ud800"), ("program", 17), ("address", 5),
                       ("callback", 13), ("entry", 5), ("filter", 24), ("extra", 0)):
        yield canonical(base | {key: value})


def validate(request, rows):
    """Check complete vector edits, cursor isolation, filter polarity, errors and retained state.

    Fresh decoded payloads and hidden IT remain native regression inputs. A retained
    independent checker additionally validates the control-flow-filter subset's fetches.
    """
    arch = ARCHES.index(request["arch"])
    mode, action, route = request["filter"], request["callback"], request["entry"]
    start = STARTS[request["address"]]
    memory = STOP.initial_memory(arch, request["program"], start) if arch < 3 else {}
    pc, thumb = (0x4000 if arch < 3 else 0), arch == 1
    changed = sticky_memory = sticky_register = False
    reads = 0
    checks = position = 0

    def check(condition, label):
        nonlocal checks
        assert condition, (request, label)
        checks += 1

    def environment(items):
        return [item | dict(cpu_thumb=thumb, pc=str(pc)) for item in items]

    def relabel(item, address=None, size=None):
        if address is not None:
            item["address"] = str(address)
            item["printed"] = f"0x{address:x}: {item['text']}"
        if size is not None:
            item["size"] = size
        item["next"] = str((int(item["address"]) + item["size"]) & MASK)

    for step in range(2):
        check(rows[position] == ["state", step, thumb, pc], "retained initial CPU state")
        position += 1
        if arch < 3:
            expected = [[(start + i) & MASK, (start + i) & MASK in memory,
                         memory.get((start + i) & MASK, 0)] for i in range(32)]
            check(rows[position] == ["memory-state", step, expected], "exact initial sparse bytes")
            position += 1
        end = position
        while rows[end][0] != "state":
            end += 1
        section = rows[position:end]
        position = end
        check(all(row[1] == step for row in section), "ordered step membership")
        results = [row for row in section if row[0] == "result"]
        check(len(results) == 1, "one outer result")
        result = results[0]
        items = [row[2] for row in section if row[0] == "instruction"]
        check(result[3] == len(items) and result[2] == (result[4] == ""), "result size and diagnostic")
        if arch == 3:
            check(section == [["result", step, False, 0, UNCONFIGURED]], "architecture precedes null filter")
        else:
            entries = [row for row in section if row[0] == "entry"]
            entered = bool(route and (route < 3 or step == 0))
            escaped = bool([row for row in section if row[0] == "entry-error"])
            check(entries == ([["entry", step, "memory" if route in (1, 3) else "register"]] if entered else []), "entry route")
            check([row for row in section if row[0] == "exit"] == ([["exit", step]] if entered and not escaped else []), "entry cleanup or escaping error")
            check(not escaped or route >= 3 and step == 0 and not result[2], "escaping entry error")
            check([row for row in section if row[0] == "entry-error"] ==
                  ([["entry-error", step, result[4]]] if escaped else []), "escaping diagnostic exact")
            cursor, calls, working = start, 0, []
            last_stop = False
            fetch_callbacks = 0
            memory_suppressed = sticky_memory or entered and route in (1, 3)
            register_suppressed = sticky_register or entered and route in (2, 4)
            before = after = None
            for index, row in enumerate(section):
                kind = row[0]
                if kind == "memory":
                    check(not memory_suppressed and not sticky_memory, "memory recursion and sticky suppression")
                    check(row[3:] == [1, thumb, pc], "byte callback current CPU state")
                    fetch_callbacks += 1
                    reads += 1
                    if action == 3 and reads == 3 or action == 9 and reads == 17:
                        sticky_memory = True
                elif kind == "register":
                    check(not register_suppressed and not sticky_register, "register recursion and sticky suppression")
                    check(row[2:] == [353 if arch == 2 else 1300, thumb, pc], "PC callback live CPU state")
                elif kind == "patch":
                    check(action == 2 and not changed, "one fetch patch")
                    memory[row[2]], changed = row[3], True
                elif kind == "mid-patch":
                    check(action == 11 and not changed, "one mid-fetch patch")
                    memory[row[2]] = memory[row[3]] = 255
                    changed = True
                elif kind == "clear":
                    check(action == 8 and not changed, "one callback clear")
                    for offset in range(row[3]):
                        memory.pop((row[2] + offset) & MASK, None)
                    changed = True
                elif kind == "mode":
                    check(action in (4, 5, 6) and not changed, "callback mode change")
                    pc, thumb, changed = (0x5001 if arch == 2 else 0x5000), False, True
                    check(row[2:] == [thumb, pc], "callback PC and mode")
                    if action == 6:
                        sticky_register = True
                elif kind in ("nested-enter", "descriptor"):
                    changed = True
                elif kind == "filter-enter":
                    check(not last_stop and mode != 16, "no filter after stop or null")
                    enabled = (action or route in (1, 3)) and not memory_suppressed and not sticky_memory
                    check(fetch_callbacks == (16 if enabled else 0), "complete outer fetch callback dispatch")
                    fetch_callbacks = 0
                    calls += 1
                    check(row[2:] == [calls, len(working) + 1], "exact append before each filter")
                    before = []
                    for following in section[index + 1:]:
                        if following[0] != "filter-before":
                            break
                        before.append(following[2])
                    check(len(before) == len(working) + 1, "complete before-vector")
                    check(before[:-1] == environment(working), "prior filter mutations survive append")
                    fresh = before[-1]
                    check("thumb" not in fresh and fresh["size"] in (2, 4), "defined copied decode")
                    check(int(fresh["address"]) == (cursor or pc), "cursor independent of edited labels and sizes")
                    check(int(fresh["next"]) == (int(fresh["address"]) + fresh["size"]) & MASK, "wrapping fresh next")
                    check(len(fresh["buffer"]) == 16, "full fetched storage")
                    cursor = (cursor + fresh["size"]) & MASK
                    after = deepcopy(before)
                    if mode in (4, 5, 12, 17):
                        if mode in (4, 5):
                            after.clear()
                        elif mode == 17:
                            after.pop()
                    elif mode == 6 and len(after) > 1:
                        after.pop(0)
                    elif mode == 7:
                        relabel(after[-1], address=0x9000 + calls)
                    elif mode in (8, 21):
                        relabel(after[-1], size=0 if mode == 8 else 0xffffffff)
                    elif mode == 9:
                        after.append(deepcopy(after[-1]))
                    elif mode == 10:
                        after.reverse()
                    elif mode == 18:
                        after = [after[-1]]
                        relabel(after[-1], address=0x7777, size=1)
                elif kind == "filter-clear":
                    check(mode == 12 and row[2:] == [start, 32], "filter clear at invocation")
                    for offset in range(32):
                        memory.pop((start + offset) & MASK, None)
                elif kind == "filter-mode":
                    check(mode == 13 and calls == 1, "filter changes live mode once")
                    pc = 0x5001 if arch == 2 else 0x5000
                    # PC writes force ARM32 Thumb before the explicit inversion.
                    thumb = False
                    check(row[2:] == [thumb, pc], "filter mode and PC")
                elif kind == "filter-pc":
                    check(mode == 19 and calls == 2, "filter mutation before error")
                    pc, thumb = (0x6001, False) if arch == 2 else (0x6000, True)
                    check(row[2:] == [thumb, pc], "error retains filter PC write")
                elif kind == "filter-thumb-written":
                    check(mode == 22 and row[2:] == [True], "explicit write without reading copied Thumb")
                elif kind == "filter-return":
                    actual_after = []
                    previous = index - 1
                    while previous >= 0 and section[previous][0] == "filter-after":
                        actual_after.insert(0, section[previous][2])
                        previous -= 1
                    check(actual_after == environment(after), "all defined filtered fields exact")
                    stop = (mode in (0, 4, 9, 18, 22) or
                            mode in (2, 13, 14, 15, 23) and calls >= 2 or
                            mode == 3 and before[-1]["control"] or
                            mode in (6, 7, 8, 10, 21) and calls >= 3 or
                            mode == 20 and len(after) >= 3)
                    check(row[2:] == [calls, bool(stop), len(after)], "true stops; false continues")
                    last_stop, working = bool(stop), actual_after
                    # Nested decoding inside the filter precedes this boundary; only
                    # callbacks after its return belong to the next outer fetch.
                    fetch_callbacks = 0
                elif kind == "filter-throw":
                    check((mode == 11 or mode == 19 and calls == 2) and row[2] == calls, "filter error timing")
                    check(not result[2] and result[4] == ("filter-stop" if mode == 11 else "later-filter-stop"), "exact propagated filter error")
                elif kind in ("filter-before", "filter-after", "instruction", "probe", "nested-instruction", "filter-nested-instruction"):
                    check("thumb" not in row[2], "never query uninitialized native copied Thumb")
            if mode == 16:
                check(result == ["result", step, False, 0, NULL_FILTER] and calls == 0, "null precedes undefined memory")
                check(not [row for row in section if row[0] in ("memory", "register")], "null avoids fetch/decode callbacks")
            if result[2]:
                check(items == environment(working), "complete returned vector preserves all edits")
                check(last_stop or cursor not in memory, "success stops only on true or undefined start")
                check([row for row in section if row[0] == "block"] ==
                      [["block", step, len(items), "\n".join(item["printed"] for item in items)]], "exact block display")
                for name, offset in (("first", 0), ("last", -1)):
                    endpoint = ([name, step, True, int(items[offset]["address"]), ""] if items else
                                [name, step, False, 0, f"BasicBlock::get{name.title()}Address(): No instruction in the block."])
                    check([row for row in section if row[0] == name] == [endpoint], "exact endpoint")
            else:
                check(not [row for row in section if row[0] in ("block", "first", "last", "instruction")], "error yields no partial block")
            check(len([row for row in section if row[0] == "probe"]) == 1, "retained same-CPU follow-up probe")
            if escaped:
                if route == 3:
                    sticky_memory = True
                else:
                    sticky_register = True
        check(rows[position] == ["state", step, thumb, pc], "post-call CPU mutations survive")
        position += 1
        if arch < 3:
            expected = [[(start + i) & MASK, (start + i) & MASK in memory,
                         memory.get((start + i) & MASK, 0)] for i in range(32)]
            check(rows[position] == ["memory-state", step, expected], "post-call sparse memory")
            position += 1
    check(position == len(rows), "all ordered rows consumed")
    if mode == 3 and route < 3:
        subset = [row for row in rows if not row[0].startswith("filter-")]
        checks += STOP.validate({key: value for key, value in request.items() if key != "filter"}, subset)
    return checks
