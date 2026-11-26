"""Observe native concrete callbacks independently of the public scenario's return value."""


def install_callbacks(ctx, mode, phase, events, register_var, triton):
    """Install native event observers and requested write failures into the fixture Context."""
    def hook(kind):
        """Retain nested graph observations before an optional native callback failure."""
        def invoke(owner, operand, *value):
            key = operand.getId() if kind[0] == "r" else operand.getAddress()
            events.append([kind, str(key), str(value[0]) if value else "", str(owner.getConcreteVariableValue(register_var))])
            if phase[0] == "update" and ((mode == 2 and kind == "rw") or (mode == 3 and kind == "mw")):
                raise RuntimeError("input write blocked")
        return invoke

    if mode:
        for kind, callback in (("rr", triton.CALLBACK.GET_CONCRETE_REGISTER_VALUE), ("rw", triton.CALLBACK.SET_CONCRETE_REGISTER_VALUE), ("mr", triton.CALLBACK.GET_CONCRETE_MEMORY_VALUE), ("mw", triton.CALLBACK.SET_CONCRETE_MEMORY_VALUE)):
            ctx.addCallback(callback, hook(kind))
