"""Prepare a memory-aware verification seam while retaining earlier adapters unchanged."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Reuse public execution routes and add native memory observations and callbacks."""
    source = (ROOT / "rust/reference/aarch64_bitops.py").read_text(encoding="utf-8")
    source = source.replace("bit manipulation", "memory").replace("aarch64-bitops-fixtures", "aarch64-memory-fixtures")
    source = source.replace('arg["hook"] < 9', 'arg["hook"] < 12')
    source = source.replace('"c", "v")\n    for name, value', '"c", "v", "q0", "q1", "q2", "sp")\n    for name, value')
    source = source.replace('(arg["seed"] >> 3) & 1)):', '(arg["seed"] >> 3) & 1, seed, seed, 0, 0x1040)):')
    source = source.replace('("x1", "x30", "n", "z", "c", "v")', '("x1", "x30", "n", "z", "c", "v", "q1")')
    needle = '    trace, faults, error = [], [], None'
    setup = '''    ctx.setConcreteMemoryAreaValue(0x0ff0, bytes((index * 37 + arg["seed"] * 17 + 128) & 255 for index in range(96)), False)
    if mode not in (0, 5):
        for offset in range(0, 32, 8):
            ctx.symbolizeMemory(t.MemoryAccess(0x1000 + offset, 8), "memory-" + str(offset))
    if mode in (2, 4, 7):
        for offset in (0, 7, 15, 24, 31):
            ctx.taintMemory(0x1000 + offset)
'''
    source = source.replace(needle, setup + needle)
    needle = '    if hook:\n        for callback'
    callbacks = '''    def read_memory(owner, memory):
        nonlocal fired
        trace.append(["read-memory", str(memory.getAddress()), memory.getSize()])
        if hook == 9 and not fired:
            fired = True
            raise RuntimeError("memory-read-stop")
        if hook == 11 and not fired:
            fired = True
            owner.taintMemory(memory.getAddress())
            owner.setConcreteRegisterValue(owner.registers.x11, 0x1020, False)

    def write_memory(owner, memory, value):
        nonlocal fired
        trace.append(["write-memory", str(memory.getAddress()), memory.getSize(), str(value)])
        if hook == 10 and not fired:
            fired = True
            raise RuntimeError("memory-write-stop")

    if hook:
        ctx.addCallback(t.CALLBACK.GET_CONCRETE_MEMORY_VALUE, read_memory)
        ctx.addCallback(t.CALLBACK.SET_CONCRETE_MEMORY_VALUE, write_memory)
'''
    source = source.replace(needle, callbacks + needle)
    source = source.replace('ctx.getConcreteMemoryAreaValue(0x1000, 8, False).hex()', 'ctx.getConcreteMemoryAreaValue(0x0ff0, 96, False).hex(),\n            "memory_taint": [ctx.isMemoryTainted(t.MemoryAccess(0x0ff0 + i, 1)) for i in range(96)],\n            "symbolic_memory": [[str(a), e.getId(), _node(e.getAst()), e.isTainted()] for a, e in sorted(ctx.getSymbolicMemory().items())]')
    (ROOT / "rust/reference/aarch64_memory.py").write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
