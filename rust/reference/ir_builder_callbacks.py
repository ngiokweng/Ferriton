"""Native PC/simplification callbacks, including recorded nested failures."""

from aarch64_dataflow import _node


def install(ctx, t, native, arg, inst, events):
    """Install native events and failure injection without changing exported scenario errors."""
    fired = False
    def read(owner, register):
        nonlocal fired
        events.append(["read", register.getId(), len(inst.getSymbolicExpressions()), str(inst.getAddress())])
        if register.getId() == owner.registers.pc.getId() and not fired:
            fired = True
            if arg["hook"] == 1: owner.setConcreteRegisterValue(register, 0x6000, False)
            if arg["hook"] == 2: raise RuntimeError("builder-pc-stop")

    def simplify(owner, node):
        nonlocal fired
        events.append(["simplify", *_node(node)])
        if not fired and arg["hook"] in (3, 4):
            fired = True
            if arg["hook"] == 4: raise RuntimeError("builder-simplify-stop")
            nested = t.Instruction()
            nested.setAddress(0x9000)
            native.control(owner, nested, "pre")
            native.control(owner, nested, "post")
            events.append(["nested", str(nested.getAddress()), len(nested.getSymbolicExpressions())])
        return node

    if arg["hook"]:
        ctx.addCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, read)
        ctx.addCallback(t.CALLBACK.SYMBOLIC_SIMPLIFICATION, simplify)

