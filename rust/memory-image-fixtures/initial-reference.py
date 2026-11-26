"""Characterize native sparse image loading, invalidation and execution."""

from functools import cache
import json
from pathlib import Path
import sys
from aarch64_dataflow import _native, _node


@cache
def _observers():
    """Load independent observers of omitted methods from unchanged native builds."""
    _native()
    root = Path(__file__).resolve().parents[1]
    for folder in ("memory-image", "concrete-state", "engine-lifecycle"):
        sys.path.insert(0, str(root / (folder + "-fixtures/native-build/Release")))
    import _memory_image_oracle as ranges
    import _concrete_state_oracle as state
    import _engine_lifecycle_oracle as lifecycle
    return ranges, state, lifecycle


def scenario(request: str) -> str:
    """Return physical, symbolic, taint, callback and range observations after each step."""
    try:
        arg = json.loads(request)
        bounds = dict(arch=4, base=3, length=7, state=5, entry=2, hook=3)
        if not isinstance(arg, dict) or set(arg) != set(bounds): return '"invalid request"'
        if any(type(arg[k]) is not int or not 0 <= arg[k] < n for k, n in bounds.items()): return '"invalid request"'
    except (ValueError, TypeError): return '"invalid request"'
    t, _ = _native()
    ranges, native, lifecycle = _observers()
    ctx = t.TritonContext() if not arg["arch"] else t.TritonContext(t.ARCH.AARCH64 if arg["arch"] == 1 else t.ARCH.ARM32)
    ctx.setThumb(arg["arch"] == 3)
    base = (0x4000, 0, (1 << 64) - 3)[arg["base"]]
    length = (0, 1, 3, 64, 65, 96, 129)[arg["length"]]
    mask = (1 << 64) - 1
    payload = bytes((i * 17) % 256 for i in range(length))
    events, outputs, kept = [], [], []
    if arg["arch"]:
        if arg["state"] in (2, 3): ctx.setMode(t.MODE.ALIGNED_MEMORY if arg["state"] == 2 else t.MODE.MEMORY_ARRAY, True)
        ctx.setConcreteMemoryAreaValue(base, payload, False)
        if arg["state"] in (1, 2, 3):
            kept.append(ctx.symbolizeMemory(t.MemoryAccess(base, 1), "image_byte"))
            ctx.taintMemory(t.MemoryAccess(base, 1))
        native.exclusive(ctx, base, 1, True)
        if arg["state"] == 4: lifecycle.control(ctx, "remove")

    def capture(name, operation):
        """Retain the state completed before a native operation fails."""
        try: outputs.append([name, operation()])
        except Exception as error: outputs.append([name, {"error": str(error)}])

    def snapshot(name):
        """Observe membership and analysis state without firing concrete callbacks."""
        capture(name + ":map", lambda: [[str(a), b] for a, b in sorted(native.memory(ctx))])
        capture(name + ":defined", lambda: [ranges.range(ctx, "defined", a, n) for a, n in ((base, length), (base, 0), ((base + length) & mask, 1), ((base + 1) & mask, max(length - 2, 0)))])
        capture(name + ":read", lambda: list(ctx.getConcreteMemoryAreaValue(base, min(length + 2, 8), False)))
        capture(name + ":symbolic", lambda: [[str(a), e.getId(), _node(e.getAst())] for a, e in sorted(ctx.getSymbolicMemory().items())])
        capture(name + ":taint", lambda: ctx.isMemoryTainted(t.MemoryAccess(base, 1)))
        if arg["arch"]: capture(name + ":exclusive", lambda: bool(native.exclusive(ctx, base, 1)))

    def write(owner, memory, value):
        """Record write order and fail before the third physical byte when requested."""
        events.append(["write", str(memory.getAddress()), str(value)])
        if arg["hook"] == 2 and memory.getAddress() == ((base + 2) & mask): raise TypeError("image write stopped")

    if arg["arch"] and arg["hook"]: ctx.addCallback(t.CALLBACK.SET_CONCRETE_MEMORY_VALUE, write)

    def actions():
        """Invalidate a hole then the image, preserving unrelated state, before reloading."""
        snapshot("before")
        capture("clear-hole", lambda: ranges.range(ctx, "clear", (base + 1) & mask, max(length - 2, 0)))
        snapshot("hole")
        capture("clear-image", lambda: ranges.range(ctx, "clear", base, length))
        snapshot("cleared")
        capture("clear-empty", lambda: ranges.range(ctx, "clear", base, 0))
        capture("reload", lambda: ctx.setConcreteMemoryAreaValue(base, payload, True))
        snapshot("reloaded")

    if arg["arch"] and arg["entry"]:
        reg = ctx.getRegister("x7" if arg["arch"] == 1 else "r7")
        def callback(owner, register):
            """Perform the same range transaction through a suspended concrete read."""
            events.append(["enter", register.getId()])
            actions()
            events.append(["leave", register.getId()])
        ctx.addCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, callback)
        capture("trigger", lambda: str(ctx.getConcreteRegisterValue(reg)))
    else: actions()
    return json.dumps(dict(outputs=outputs, events=events), separators=(",", ":"))
