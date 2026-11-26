"""Create a system-register-aware native observation seam from established routes."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Keep native callbacks and six public routes while observing system registers."""
    source = (ROOT / "rust/reference/aarch64_bitops.py").read_text(encoding="utf-8")
    source = source.replace("bit manipulation", "system and authenticated control").replace("aarch64-bitops", "aarch64-system")
    source = source.replace('"c", "v")\n    for name, value', '"c", "v", "tpidr_el0", "tpidrro_el0", "tpidr_el1", "nzcv")\n    for name, value')
    source = source.replace('(arg["seed"] >> 3) & 1)):', '(arg["seed"] >> 3) & 1, seed, seed, seed, seed)):')
    source = source.replace('("x1", "x30", "n", "z", "c", "v")', '("x1", "x30", "n", "z", "c", "v", "pc", "tpidr_el0", "tpidrro_el0", "tpidr_el1", "nzcv")')
    source = source.replace('arg["hook"] < 9', 'arg["hook"] < 11')
    source = source.replace('        if hook == 7 and not fired:', '''        if hook == 9 and not fired:
            fired = True
            nested = t.Instruction(bytes.fromhex("000020d4"))
            nested.setAddress(0x8000)
            faults.append(owner.processing(nested))
            trace.append(["nested", _instruction(nested)])
        if hook == 10 and not fired:
            fired = True
            owner.untaintRegister(owner.registers.pc)
            owner.untaintRegister(owner.registers.x1)
        if hook == 7 and not fired:''')
    (ROOT / "rust/reference/aarch64_system.py").write_text(source, encoding="utf-8")
    source = (ROOT / "rust/aarch64-memory-fixtures/setup.py").read_text(encoding="utf-8")
    source = source.replace("aarch64-memory", "aarch64-system").replace("aarch64_memory", "aarch64_system")
    (Path(__file__).parent / "setup.py").write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
