"""Prepare the native SIMD observation seam before recording any expected result."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Extend established public routes with vector state and per-element memory hooks."""
    source = (ROOT / "rust/reference/aarch64_system.py").read_text(encoding="utf-8")
    source = source.replace("system and authenticated control", "native SIMD").replace("aarch64-system", "aarch64-simd")
    source = source.replace('"tpidr_el0", "tpidrro_el0", "tpidr_el1", "nzcv"', '"v0", "v1", "v2", "v3"')
    source = source.replace('seed, seed, seed, seed)):', '(1 << 128) - 1, seed | ((seed ^ ((1 << 64) - 1)) << 64), (1 << 128) - 1, 0x0102030405060708090a0b0c0d0e0fff)):')
    source = source.replace('    if mode not in (0, 5):', '''    ctx.setConcreteMemoryAreaValue(0x1000, bytes((i * 17 + arg["seed"]) & 255 for i in range(128)))
    if mode not in (0, 5):
        for address in (0x1000, 0x1007, 0x101f, 0x102f):
            ctx.symbolizeMemory(t.MemoryAccess(address, 1), f"byte_{address:x}")
    if mode in (2, 4, 7):
        for address in (0x1000, 0x1005, 0x101f, 0x102f):
            ctx.taintMemory(address)
    if mode not in (0, 5):''')
    source = source.replace('register.getName() == "x2"', 'register.getName() in ("x2", "v2")')
    source = source.replace('owner.untaintRegister(owner.registers.x1)', 'owner.untaintRegister(owner.registers.v1)')
    source = source.replace('    if hook:\n', '''    def read_memory(owner, memory):
        nonlocal fired
        trace.append(["read-memory", str(memory.getAddress()), memory.getSize()])
        if hook == 11 and not fired:
            fired = True
            raise RuntimeError("simd-memory-stop")
        if hook == 12 and not fired:
            fired = True
            owner.setConcreteMemoryValue(memory.getAddress(), 0xab, False)
            owner.taintMemory(memory.getAddress())

    if hook:
        ctx.addCallback(t.CALLBACK.GET_CONCRETE_MEMORY_VALUE, read_memory)
''')
    source = source.replace('arg["hook"] < 11', 'arg["hook"] < 13')
    source = source.replace('0x1000, 8, False', '0x1000, 128, False')
    (ROOT / "rust/reference/aarch64_simd.py").write_text(source, encoding="utf-8")
    source = (ROOT / "rust/aarch64-system-fixtures/setup.py").read_text(encoding="utf-8")
    source = source.replace("aarch64-system", "aarch64-simd").replace("aarch64_system", "aarch64_simd")
    (Path(__file__).parent / "setup.py").write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
