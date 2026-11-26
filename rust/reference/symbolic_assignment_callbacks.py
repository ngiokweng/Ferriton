"""Observe native symbolic assignment callback order and partial failure state."""


def install(ctx, triton, hook, events, expression, replacement, active):
    """Install write/AST observers, with an optional failure or live-root replacement."""
    count = [0]

    def write(kind):
        """Create a physical-write observer that sees already installed symbolic owners."""
        def callback(owner, operand, value):
            if not active[0]: return
            key = operand.getId() if kind == "rw" else operand.getAddress()
            events.append([kind, str(key), str(value), len(owner.getSymbolicMemory()), expression.getType()])
            if (hook == 2 and kind == "rw") or (hook == 3 and kind == "mw"):
                raise RuntimeError("assignment write blocked")
        return callback

    def symbolic(owner, node):
        """Observe descending byte publication and mutate the retained expression's live AST."""
        if not active[0]: return node
        count[0] += 1
        events.append(["s", node.getBitvectorSize(), len(owner.getSymbolicMemory()), expression.getType()])
        if count[0] == 2:
            if hook == 4: return None
            if hook == 5: expression.setAst(replacement)
            if hook in (6, 7): owner.setMode(triton.MODE.MEMORY_ARRAY, hook == 7)
        return node

    if hook:
        ctx.addCallback(triton.CALLBACK.SET_CONCRETE_REGISTER_VALUE, write("rw"))
        ctx.addCallback(triton.CALLBACK.SET_CONCRETE_MEMORY_VALUE, write("mw"))
        ctx.addCallback(triton.CALLBACK.SYMBOLIC_SIMPLIFICATION, symbolic)
