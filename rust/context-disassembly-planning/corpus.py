"""Finite decoder workloads and source-derived checks, separate from native snapshots."""

import itertools
import json

ARCHES = ("arm32", "thumb", "aarch64", "unconfigured")
PROGRAMS = (
    (("00f020e3",), ("000000ea", "00f020e3"), ("1eff2fe1", "00f020e3"),
     ("04001fe5", "020011e7"), ("010080e2", "", "00f020e3"),
     ("04001fe5", "ffffffff", "00f020e3"), ("00f020e300f020e3",),
     ("610020e0", "010080e2"), ("100a00ee", "ba0f07ee", "00f020e3"),
     ("", "00", "ffffffff", "00f020e3")),
    (("00bf",), ("00e0", "00bf"), ("00bd", "00bf"), ("0048", "0130"),
     ("0020", "", "00bf"), ("0048", "ffffffff", "00bf"), ("00bf00bf",),
     ("0cbf", "0020", "0120", "0020"), ("08bf", "08bf", "0020", "00bf"),
     ("", "00", "ffffffff", "00bf")),
    (("1f2003d5",), ("00000014", "1f2003d5"), ("c0035fd6", "1f2003d5"),
     ("200040f9", "1f2003d5"), ("200080d2", "", "1f2003d5"),
     ("200040f9", "ffffffff", "1f2003d5"), ("1f2003d51f2003d5",),
     ("0b02008b", "20003bd5", "20f44f38", "200c044e"),
     ("2080228b", "20c0228b", "007508d5", "000080f9"),
     ("", "00", "ffffffff", "1f2003d5")),
)
PRESERVED = ("thread", "prefix", "taken", "tainted", "symbolized", "loads", "stores",
             "reads", "writes", "immediates", "undefined", "expressions")
UNCONFIGURED = "Context::checkArchitecture(): You must define an architecture."


def canonical(value):
    """Return compact, sorted JSON for a request or observation."""
    return json.dumps(value, sort_keys=True, separators=(",", ":"))


def workloads():
    """Yield both ARM modes, AArch64, and unconfigured boundary workloads."""
    for arch, program, address, seed, callback, entry in itertools.product(
            ARCHES[:3], range(10), range(5), range(2), range(4), range(2)):
        yield dict(arch=arch, program=program, address=address, seed=seed, callback=callback, entry=entry)
    for program, address, seed in itertools.product(range(10), range(5), range(2)):
        yield dict(arch="unconfigured", program=program, address=address, seed=seed, callback=0, entry=0)


def invalid_requests():
    """Yield strict JSON/schema, exact-int, range and Unicode transport traps."""
    base = next(workloads())
    yield from ("", "null", "[]", "true", "0", '"text"', "{", "[" * 1100, "NaN", "Infinity")
    for key in base:
        missing = dict(base)
        del missing[key]
        yield canonical(missing)
        bad = (None, True, False, 0, [], {}, "ARM32", "中", "\ud800") if key == "arch" else (
            None, True, False, [], {}, "0", 0.0, -1, 100, 2**64, float("nan"), float("inf"))
        for value in bad:
            yield canonical(base | {key: value})
    yield canonical(base | {"extra": 0})
    yield canonical(base | {"arch": "unconfigured", "entry": 1})
    yield canonical(base | {"arch": "unconfigured", "callback": 1})


def validate(request, rows):
    """Check source-derived sequencing/preservation; return the assertion count.

    Decoded IDs, text and complete operands are native regression evidence.
    This model does not reimplement Capstone or derive those decoded fields.
    """
    arch = ARCHES.index(request["arch"])
    codes = PROGRAMS[arch if arch < 3 else 0][request["program"]]
    seed, entry, callback, addr = (request[key] for key in ("seed", "entry", "callback", "address"))
    assert isinstance(rows, list)
    cursor = checks = 0
    previous = None
    suppressed = False
    armed = True
    pc = 0x4000 if addr in (1, 3) else ((1 << (64 if arch == 2 else 32)) - 1) if addr == 2 else 0
    if arch in (0, 1):
        pc &= ~1
    thumb = arch == 1
    for step, code in enumerate(codes):
        before_row = rows[cursor]
        cursor += 1
        assert before_row[:2] == ["before", step]
        before = before_row[2]
        assert before["size"] == len(code) // 2
        assert before["address"] == str(0x1000 if addr == 3 else (2**64 - 1) if addr == 4 else 0)
        prefix = list(bytes.fromhex(code))
        wanted_buffer = list(previous["buffer"]) if previous else list(range(0xa0, 0xb0)) if seed else [0] * 16
        wanted_buffer[:len(prefix)] = prefix
        assert before["buffer"] == wanted_buffer
        checks += 4
        if previous:
            for key in before.keys() - {"address", "next", "size", "buffer", "printed"}:
                assert before[key] == previous[key], (request, step, key)
                checks += 1
        if entry:
            assert rows[cursor] == ["memory-enter", step]
            cursor += 1
            checks += 1
        visits = []
        while rows[cursor][0] in ("register", "mutation"):
            visits.append(rows[cursor])
            cursor += 1
        must_read = arch < 3 and bool(code) and addr < 3
        fail = must_read and callback == 3 and armed and not suppressed
        if must_read and callback and not suppressed:
            assert visits[0][0:2] == ["register", step]
            assert visits[0][3:] == [thumb, pc]
            checks += 2
            if callback >= 2 and armed:
                armed = False
                pc = 0x5001 if arch == 2 else 0x5000
                # ARM PC writes set Thumb before the explicit inversion in the callback.
                thumb = False
                assert visits[1] == ["mutation", step, thumb, pc]
                assert len(visits) == 2
                checks += 2
                if fail:
                    suppressed = True
            else:
                assert len(visits) == 1
                checks += 1
        else:
            assert not visits
            checks += 1
        status = rows[cursor]
        assert status[:2] == ["status", step]
        cursor += 1
        if entry:
            assert rows[cursor] == ["memory-exit", step]
            cursor += 1
            checks += 1
        after_row = rows[cursor]
        cursor += 1
        assert after_row[:2] == ["after", step]
        after = after_row[2]
        assert after["cpu_thumb"] == thumb and after["pc"] == str(pc if arch < 3 else 0)
        assert after["next"] == str((int(after["address"]) + after["size"]) % 2**64)
        assert after["buffer"] == before["buffer"]
        for state in (before, after):
            assert state["printed"] == f"0x{int(state['address']):x}: " + (state["text"] or "<not disassembled>")
        for key in PRESERVED:
            assert after[key] == before[key], (request, step, key)
            checks += 1
        checks += 8
        if arch == 3:
            assert status == ["status", step, False, UNCONFIGURED]
            assert after == before
            checks += 2
        elif not code:
            label = "AArch64Cpu" if arch == 2 else "Arm32Cpu"
            assert status == ["status", step, False, label + "::disassembly(): Opcode and opcodeSize must be definied."]
            assert after == before
            checks += 2
        elif fail:
            assert status == ["status", step, False, "pc-stop"]
            for key in before.keys() - {"operands", "pc", "cpu_thumb"}:
                assert after[key] == before[key], (request, step, key)
                checks += 1
            assert after["operands"] == []
            checks += 2
        else:
            assert after["address"] == (str(pc) if addr < 3 else before["address"])
            checks += 1
            if status[2]:
                assert status[3] == ""
                assert after["architecture"] == (1 if arch == 2 else 2)
                assert after["branch"] or not before["branch"]
                assert after["control"] or not before["control"]
                assert after["thumb"] == (before["thumb"] if arch == 2 else thumb)
                checks += 5
            elif "Failed to disassemble" in status[3]:
                assert after["operands"] == []
                for key in ("text", "architecture", "type", "condition", "size", "thumb", "writeback", "update", "branch", "control"):
                    assert after[key] == before[key], (request, step, key)
                    checks += 1
                checks += 1
        previous = after
    assert cursor == len(rows)
    return checks + 1
