"""Characterize reusable native Context sessions and retained AST ownership."""

from functools import cache
import json
from pathlib import Path
import sys
from aarch64_dataflow import _native, _node


@cache
def _observer():
    """Load only the independent observer of omitted native public methods."""
    _native()
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "engine-lifecycle-fixtures/native-build/Release"))
    import _engine_lifecycle_oracle
    return _engine_lifecycle_oracle


def scenario(request: str) -> str:
    """Return exact lifecycle, guard, graph, callback and ARM execution observations."""
    try:
        arg = json.loads(request)
        bounds = dict(arch=4, action=6, representation=4, seed=3, entry=2, mode=3)
        if not isinstance(arg, dict) or set(arg) != set(bounds): return '"invalid request"'
        if any(type(arg[k]) is not int or not 0 <= arg[k] < n for k, n in bounds.items()): return '"invalid request"'
    except (ValueError, TypeError): return '"invalid request"'
    t, _ = _native()
    native = _observer()
    ctx = t.TritonContext() if arg["arch"] == 0 else t.TritonContext(t.ARCH.AARCH64 if arg["arch"] == 1 else t.ARCH.ARM32)
    ctx.setThumb(arg["arch"] == 3)
    ctx.setMode(t.MODE.PC_TRACKING_SYMBOLIC, False)
    if arg["mode"]: ctx.setMode(t.MODE.ALIGNED_MEMORY if arg["mode"] == 1 else t.MODE.MEMORY_ARRAY, True)
    outputs, events, kept = [], [], []

    def capture(name, operation):
        """Preserve errors and every observation completed before a partial failure."""
        try: outputs.append([name, operation()])
        except Exception as error: outputs.append([name, {"error": str(error)}])

    capture("set-mode", lambda: native.control(ctx, "setmode", arg["representation"]))
    old_ast = ctx.getAstContext()
    width = 64 if arg["arch"] == 1 else 32
    value = (0, 37, (1 << width) - 1)[arg["seed"]]
    source = result = expression = root = variable = None
    code = (0x91001401).to_bytes(4, "little") if arg["arch"] == 1 else (0xe2801005).to_bytes(4, "little") if arg["arch"] == 2 else (0x1d41).to_bytes(2, "little")
    if arg["arch"]:
        source = ctx.getRegister("x0" if arg["arch"] == 1 else "r0")
        result = ctx.getRegister("x1" if arg["arch"] == 1 else "r1")
        ctx.setConcreteRegisterValue(source, value, False)
        ctx.setConcreteMemoryValue(0x1000, 5, False)
        variable = ctx.symbolizeRegister(source, "old_input")
        root = old_ast.variable(variable)
        first = t.Instruction(code)
        first.setAddress(0x4000)
        ctx.processing(first)
        expression = ctx.getSymbolicRegister(result)
        kept.append(first)

    def snapshot(label):
        """Inspect physical/analysis state without relying on shortcut or map iteration order."""
        capture(label + ":summary", lambda: [ctx.isArchitectureValid(), ctx.getArchitecture(), ctx.isThumb(), native.control(ctx, "mode"), ctx.isModeEnabled(t.MODE.PC_TRACKING_SYMBOLIC), ctx.isModeEnabled(t.MODE.ALIGNED_MEMORY), ctx.isModeEnabled(t.MODE.MEMORY_ARRAY)])
        if source:
            capture(label + ":physical", lambda: [str(ctx.getConcreteRegisterValue(source, False)), str(ctx.getConcreteRegisterValue(result, False)), ctx.getConcreteMemoryValue(0x1000, False), list(ctx.getConcreteMemoryAreaValue(0x1000, 3, False)), ctx.isConcreteMemoryValueDefined(0x1000, 1), ctx.getRegister(source.getName()).getId()])
            capture(label + ":taint", lambda: ctx.isRegisterTainted(source))
            capture(label + ":symbolic", lambda: [len(ctx.getSymbolicRegisters()), len(ctx.getSymbolicMemory()), len(ctx.getSymbolicExpressions()), len(ctx.getSymbolicVariables()), ctx.getPathPredicateSize()])
            capture(label + ":retained", lambda: [_node(root), _node(expression.getAst())])
        capture(label + ":build", lambda: native.control(ctx, "build"))
        capture(label + ":new-expression", lambda: ctx.newSymbolicExpression(ctx.getAstContext().bv(7, 8), "probe").getId())
        if expression: capture(label + ":lift", lambda: ctx.liftToPython(expression, False))

    snapshot("before")

    def actions():
        """Run an entire lifecycle transaction inside the owner or a concrete callback."""
        action = arg["action"]
        if action == 1:
            capture("init-live", lambda: native.control(ctx, "init"))
        elif action == 5:
            capture("reset", ctx.reset)
        else:
            capture("remove", lambda: native.control(ctx, "remove"))
            if action == 2: capture("remove-again", lambda: native.control(ctx, "remove"))
            snapshot("removed")
            if source:
                capture("write-register", lambda: ctx.setConcreteRegisterValue(source, 13, False))
                capture("write-byte", lambda: ctx.setConcreteMemoryValue(0x1000, 17, False))
                capture("write-area", lambda: ctx.setConcreteMemoryAreaValue(0x1000, bytes([21, 22, 23]), False))
                capture("empty-area", lambda: ctx.setConcreteMemoryAreaValue(0x1000, b"", False))
                if action == 3: capture("clear", lambda: native.control(ctx, "clear"))
            capture("detached-mode", lambda: native.control(ctx, "setmode", (arg["representation"] + 1) % 3))
            snapshot("written")
            if action == 4: capture("reset-detached", ctx.reset)
            else: capture("init", lambda: native.control(ctx, "init"))
        snapshot("restarted")
        if source:
            def fresh():
                """Expose same-AST variable-name reuse, including mismatched-width errors."""
                fresh_var = ctx.newSymbolicVariable(8 if arg["seed"] == 2 else width, "fresh")
                kept.append(fresh_var)
                fresh_node = ctx.getAstContext().variable(fresh_var)
                kept.append(fresh_node)
                ctx.setConcreteVariableValue(fresh_var, 9)
                return [fresh_var.getId(), _node(fresh_node), _node(root)]
            capture("fresh", fresh)
            def execute():
                """Run a fresh symbolic program on the preserved or reset physical CPU."""
                current = ctx.getRegister(source.getName())
                v = ctx.symbolizeRegister(current, "second_input")
                kept.append(v)
                inst = t.Instruction(code)
                inst.setAddress(0x5000)
                fault = ctx.processing(inst)
                kept.append(inst)
                expr = ctx.getSymbolicRegister(ctx.getRegister(result.getName()))
                return [fault, str(ctx.getConcreteRegisterValue(result, False)), _node(expr.getAst()), v.getId()]
            capture("execute", execute)
        snapshot("after")

    if arg["entry"] and source and arg["action"] not in (4, 5):
        def callback(owner, reg):
            """Change analysis engines while the same physical CPU read is suspended."""
            events.append(["enter", reg.getId()])
            actions()
            events.append(["leave", reg.getId()])
        ctx.addCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, callback)
        capture("trigger", lambda: str(ctx.getConcreteRegisterValue(source)))
    else: actions()
    return json.dumps(dict(outputs=outputs, events=events), separators=(",", ":"))
