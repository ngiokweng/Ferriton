"""Callback fixtures independent of exported explicit-dispatch observers."""


def install(ctx, t, native, arg, regs, memory, events):
    """Install inspection, hydration, partial-failure, reentry or live-append hooks."""
    if arg["hook"] == 1:
        ctx.addCallback(t.CALLBACK.SET_CONCRETE_MEMORY_VALUE, lambda *_: None)
    if arg["hook"] < 2: return
    appended = set()

    def memory_hook(owner, cell):
        """Expose original input identity, then preserve effects before refresh or failure."""
        events.append(["memory", str(cell.getAddress())])
        if arg["hook"] == 3:
            owner.setConcreteMemoryValue(cell, 5, False)
            if arg["operand"] == 1: owner.setConcreteRegisterValue(regs[3], 0x2000, False)
        if arg["hook"] == 4: raise RuntimeError("explicit callback stopped")
        if arg["hook"] == 5:
            native.dispatch(owner, 0, t.CALLBACK.GET_CONCRETE_MEMORY_VALUE, memory)
            native.dispatch(owner, 1, t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, regs[0])
        if arg["hook"] == 6 and "memory" not in appended:
            appended.add("memory")
            owner.addCallback(t.CALLBACK.GET_CONCRETE_MEMORY_VALUE, lambda _, m: events.append(["late-memory", str(m.getAddress())]))

    def register_hook(owner, register):
        """Use the same live Context and per-kind suppression as ordinary reads."""
        events.append(["register", register.getId()])
        if arg["hook"] == 3 and register.getId() == regs[0].getId(): owner.setConcreteRegisterValue(register, 37, False)
        if arg["hook"] == 4: raise RuntimeError("explicit callback stopped")
        if arg["hook"] == 5:
            native.dispatch(owner, 1, t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, regs[0])
            native.dispatch(owner, 0, t.CALLBACK.GET_CONCRETE_MEMORY_VALUE, memory)
        if arg["hook"] == 6 and "register" not in appended:
            appended.add("register")
            owner.addCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, lambda _, r: events.append(["late-register", r.getId()]))

    ctx.addCallback(t.CALLBACK.GET_CONCRETE_MEMORY_VALUE, memory_hook)
    ctx.addCallback(t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, register_hook)
