"""Native callback fixtures whose failures are observed by the scenario boundary."""


def install(ctx, t, arg, events, base):
    """Install write tracing and the recorded third-byte failure when requested."""
    if not arg["arch"] or not arg["hook"]:
        return

    def write(owner, memory, value):
        """Fail before a physical write so the observer can preserve partial state."""
        events.append(["write", str(memory.getAddress()), str(value)])
        if arg["hook"] == 2 and memory.getAddress() == ((base + 2) & ((1 << 64) - 1)):
            raise TypeError("image write stopped")

    ctx.addCallback(t.CALLBACK.SET_CONCRETE_MEMORY_VALUE, write)
