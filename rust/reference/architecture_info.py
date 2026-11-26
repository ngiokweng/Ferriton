"""Characterize native architecture discovery, parent resolution and executable NOPs."""

from functools import cache
import json
from pathlib import Path
import sys
from aarch64_dataflow import _native


@cache
def _observer():
    """Load only the separately built native overload observer."""
    _native()
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "architecture-info-fixtures/native-build/Release"))
    import _architecture_info_oracle
    return _architecture_info_oracle


def _reg(value):
    """Observe canonical metadata, including parent, width and mutability."""
    return [value.getId(), value.getName(), value.getParent(), value.getBitSize(), value.getSize(), value.getHigh(), value.getLow(), value.isMutable()]


def _instruction(value):
    """Observe raw factory defaults as well as decoded instruction metadata."""
    return [value.getOpcode().hex(), value.getAddress(), value.getSize(), value.getType(), value.getDisassembly(), value.isThumb(), value.getCodeCondition(), value.isBranch(), value.isControlFlow(), len(value.getSymbolicExpressions())]


def scenario(request: str) -> str:
    """Return exact native query results, errors, callback entry and ARM patch execution."""
    try:
        arg = json.loads(request)
        limits = dict(arch=4, kind=4, id=2001, entry=2)
        if not isinstance(arg, dict) or set(arg) != set(limits): return '"invalid request"'
        if any(type(arg[k]) is not int or not 0 <= arg[k] < limit for k, limit in limits.items()): return '"invalid request"'
    except (ValueError, TypeError): return '"invalid request"'
    t, _ = _native()
    native = _observer()
    ctx = t.TritonContext() if arg["arch"] == 0 else t.TritonContext(t.ARCH.AARCH64 if arg["arch"] == 1 else t.ARCH.ARM32)
    ctx.setThumb(arg["arch"] == 3)
    outputs, events = [], []

    def capture(name, operation):
        """Retain native error text without discarding earlier observations."""
        try: outputs.append([name, operation()])
        except Exception as error: outputs.append([name, {"error": str(error)}])

    def queries():
        """Exercise all queries within one owner or callback entry."""
        if arg["kind"] == 0:
            capture("summary", lambda: [ctx.isArchitectureValid(), ctx.getArchitecture(), ctx.getGprBitSize(), ctx.getGprSize(), native.query(ctx, "count"), ctx.isThumb()])
            capture("endian", lambda: native.query(ctx, "endian"))
            for op in ("all", "parents"):
                capture(op, lambda op=op: sorted(native.query(ctx, op), key=lambda r:r[0]))
            capture("nop", lambda: _instruction(t.Instruction(native.query(ctx, "nop"))))
        elif arg["kind"] == 1:
            capture("classify", lambda: native.query(ctx, "classify", arg["id"], arg["id"] ^ 1))
            for op in ("register", "parent", "parent_value"):
                capture(op, lambda op=op: native.query(ctx, op, arg["id"], arg["id"] ^ 1))
        else:
            capture("raw", lambda: _instruction(t.Instruction(native.query(ctx, "nop"))))
            if not arg["arch"]: return
            name = "x0" if ctx.getArchitecture() == t.ARCH.AARCH64 else "r0"
            reg = ctx.getRegister(name)
            value = (0, 1, 37, (1 << ctx.getGprBitSize()) - 1)[arg["id"] % 4]
            ctx.setConcreteRegisterValue(reg, value, False)
            inst = t.Instruction(native.query(ctx, "nop"))
            inst.setAddress(0x1000)
            capture("execute", lambda: ctx.processing(inst))
            capture("decoded", lambda: _instruction(inst))
            capture("state", lambda: [str(ctx.getConcreteRegisterValue(reg, False)), str(ctx.getConcreteRegisterValue(ctx.registers.pc, False)), ctx.isThumb()])
            if arg["kind"] == 3 and not arg["entry"]:
                ctx.setThumb(not ctx.isThumb())
                capture("toggle", lambda: _instruction(t.Instruction(native.query(ctx, "nop"))))
                ctx.setArchitecture(t.ARCH.ARM32 if arg["arch"] == 1 else t.ARCH.AARCH64)
                capture("switched", lambda: [ctx.getArchitecture(), ctx.getGprBitSize(), ctx.getGprSize(), native.query(ctx,"count"), _instruction(t.Instruction(native.query(ctx,"nop")))])

    if arg["entry"] and arg["arch"]:
        def callback(owner, memory):
            """Inspect and execute against the same native owner from a memory callback."""
            events.append([memory.getAddress(), memory.getSize()])
            queries()
        ctx.addCallback(t.CALLBACK.GET_CONCRETE_MEMORY_VALUE, callback)
        capture("trigger", lambda: str(ctx.getConcreteMemoryValue(0x1234)))
    else: queries()
    return json.dumps(dict(outputs=outputs, events=events), separators=(",", ":"))
