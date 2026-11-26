"""Observe Context taint changes inside native callbacks, including caught failures."""


def install(ctx, kind, entry, events, work):
    """Run work through the live callback owner and optionally fail after its mutations."""
    def callback(owner, register):
        """Preserve failed concrete-read suppression after observing committed taint state."""
        events.append(register.getId())
        work()
        if entry == 2: raise RuntimeError("taint callback stopped")
    ctx.addCallback(kind, callback)
