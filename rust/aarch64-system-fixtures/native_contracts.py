"""Check native observations against an independent concrete instruction-word model."""

import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "rust/reference"))
from aarch64_system import _execute, _programs, SEEDS

MASK = (1 << 64) - 1
AUTH = {0xd71f0800, 0xd71f0c00, 0xd61f0800, 0xd61f0c00,
        0xd73f0800, 0xd73f0c00, 0xd63f0800, 0xd63f0c00}


def signed(value, bits):
    """Interpret exactly `bits` low bits as a signed two's-complement integer."""
    return value - (1 << bits) if value & (1 << (bits - 1)) else value


def model(program, seed_index):
    """Interpret fixture words with Python integers and bytes, without native decode or ASTs."""
    seed = SEEDS[seed_index]
    registers = {f"x{index}": 0 for index in range(31)}
    registers.update(x0=seed, x1=seed, x3=3, x11=0x1000, x30=0x5000, pc=0x4000,
        n=seed_index & 1, z=(seed_index >> 1) & 1, c=(seed_index >> 2) & 1, v=(seed_index >> 3) & 1,
        tpidr_el0=seed, tpidrro_el0=seed, tpidr_el1=seed, nzcv=seed)
    systems = {}
    for fixture in _programs():
        for assembly, encoded in zip(fixture["assembly"], fixture["blocks"][0]["code"]):
            if isinstance(assembly, str) and assembly.startswith(("mrs ", "msr ")):
                name = assembly.split(",")[1].strip() if assembly.startswith("mrs") else assembly.split()[1].rstrip(",")
                systems[(int.from_bytes(bytes.fromhex(encoded), "little") >> 5) & 0xffff] = name
    memory = {}
    blocks = {block["address"]: block for block in program["blocks"]}
    fault = 0
    for _ in range(16):
        if registers["pc"] not in blocks or fault:
            break
        block = blocks[registers["pc"]]
        for index, encoded in enumerate(block["code"]):
            word = int.from_bytes(bytes.fromhex(encoded), "little")
            address = block["address"] + 4 * index
            destination, source = word & 31, (word >> 5) & 31
            read = lambda reg: 0 if reg == 31 else registers["x" + str(reg)]
            result = None
            pc, branch = (address + 4) & MASK, False
            if word & 0x1f000000 == 0x10000000:
                offset = signed(((word >> 29) & 3) | (((word >> 5) & 0x7ffff) << 2), 21)
                result = ((address & ~0xfff) + (offset << 12) if word >> 31 else address + offset) & MASK
            elif word & 0xffd00000 == 0xd5100000:
                name = systems[(word >> 5) & 0xffff]
                if word & (1 << 21):
                    result = registers.get(name, 0)
                else:
                    registers[name] = read(destination)
            elif word & 0xfffffc00 in AUTH:
                pc, branch = read(source), True
                if word & 0x00200000:
                    registers["x30"] = (address + 4) & MASK
            elif word & 0xfffffc1f == 0xd65f0000:
                pc, branch = read(source), True
            elif word & 0xffe0001f == 0xd4200000:
                fault = 2
            elif word & 0xffe0001f == 0xd4000001:
                pass
            elif word & 0xfffff000 == 0xdac10000 or word & 0xfffff000 == 0xdac12000:
                pass
            elif word & 0xfffff000 == 0xd5033000:
                pass
            elif word & 0xff000000 == 0x91000000:
                result = (read(source) + ((word >> 10) & 0xfff)) & MASK
            elif word & 0xffe0fc00 == 0x8b000000:
                result = (read(source) + read((word >> 16) & 31)) & MASK
            elif word & 0xffc00000 in (0xf9400000, 0xf9000000):
                location = (read(source) + ((word >> 10) & 0xfff) * 8) & MASK
                if word & (1 << 22):
                    result = int.from_bytes(bytes(memory.get(location + i, 0) for i in range(8)), "little")
                else:
                    for i, byte in enumerate(read(destination).to_bytes(8, "little")):
                        memory[location + i] = byte
            else:
                raise AssertionError(hex(word))
            if result is not None and destination != 31:
                registers["x" + str(destination)] = result
            registers["pc"] = pc
            if fault or branch:
                break
    return registers, memory, fault


def main():
    """Validate all programs, boundary seeds and both instruction/block routes against native."""
    checks = 0
    for index, program in enumerate(_programs()):
        for seed in range(8):
            registers, memory, fault = model(program, seed)
            for entry in (0, 1):
                actual = _execute(dict(program=index, seed=seed, modes=0, entry=entry, hook=0))
                assert actual["error"] is None, (program["name"], actual["error"])
                for name, observed in actual["registers"].items():
                    assert int(observed[0]) == registers[name], (program["name"], name, observed[0], registers[name])
                assert actual["memory"] == bytes(memory.get(0x1000 + i, 0) for i in range(8)).hex()
                assert (actual["faults"][-1] if actual["faults"] else 0) == fault
                checks += 1
    receipt = dict(passed=True, independent_native_cases=checks, programs=len(_programs()),
        model="Independent architectural word fields, integer registers and little-endian byte memory; no native disassembly, AST or recorded results used to compute expected state.")
    (ROOT / "rust/aarch64-system-integration/native-contracts.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt))


if __name__ == "__main__":
    main()
