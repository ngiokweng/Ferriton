"""Native callback fixtures with failures caught by the public observers."""

def install(owner, label, arg, regs, events, t):
    """Register live hooks after setup so transplant itself must emit no events."""
    for kind, key in ((t.CALLBACK.GET_CONCRETE_REGISTER_VALUE, "rr"), (t.CALLBACK.GET_CONCRETE_MEMORY_VALUE, "mr"), (t.CALLBACK.SET_CONCRETE_REGISTER_VALUE, "rw"), (t.CALLBACK.SET_CONCRETE_MEMORY_VALUE, "mw")):
        def hook(ctx, operand, *values, key=key):
            events.append([label, key])
            if label == "source" and arg["hook"] == 2 and key == "rr":
                raise TypeError("transplant read failure")
            if label == "source" and arg["hook"] == 3 and key == "rw":
                ctx.setConcreteRegisterValue(regs[4], 123)
        owner.addCallback(kind, hook)
