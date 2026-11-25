"""Check native memory programs with independent byte, width and reservation models."""

from collections import Counter
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "rust/reference"))
from aarch64_dataflow import _native

MASK64 = (1 << 64) - 1
WIDTHS = {"w": 32, "x": 64, "b": 8, "h": 16, "s": 32, "d": 64, "q": 128}


def width(register):
    """Return the assembly register's transfer width in bits."""
    return WIDTHS[register[0]]


def parent(register):
    """Map a scalar/vector alias onto its concrete storage register."""
    return ("x" if register[0] in "wx" else "q") + register[1:]


def read_register(registers, register):
    """Read the low bits independently of native subregister AST handling."""
    return registers[parent(register)] & ((1 << width(register)) - 1)


def write_register(registers, register, value):
    """Apply native W/S/D zeroing and B/H retained-parent rules with Python masks."""
    mask = (1 << width(register)) - 1
    key = parent(register)
    old = registers[key] if register[0] in "bh" else 0
    registers[key] = (old & ~mask) | (value & mask)


def transfer_size(operation, register):
    """Derive the memory element size from its mnemonic and register class."""
    if operation.endswith(("sb", "b")):
        return 1
    if operation.endswith(("sh", "h")):
        return 2
    if operation.endswith("sw"):
        return 4
    return width(register) // 8


def read_memory(memory, address, size, signed=False):
    """Read little-endian bytes and optionally interpret their sign bit."""
    return int.from_bytes(bytes(memory.get((address + i) & MASK64, 0) for i in range(size)),
                          "little", signed=signed)


def write_memory(memory, address, size, value):
    """Truncate a store to its element width and replace exactly those bytes."""
    for index in range(size):
        memory[(address + index) & MASK64] = (value >> (index * 8)) & 255


def step(assembly, address, registers, memory, monitor):
    """Interpret one fixture assembly operation without native metadata or AST results."""
    operation, operands = assembly.split(" ", 1)
    if operation == "add":
        destination, first, second = [value.strip() for value in operands.split(",")]
        addend = int(second[1:], 0) if second.startswith("#") else read_register(registers, second)
        write_register(registers, destination, read_register(registers, first) + addend)
        return
    leading = operands.split("[", 1)[0].rstrip(", ")
    tokens = [token.strip() for token in leading.split(",")]
    if "[" not in operands:
        transfer_registers, literal = tokens[:-1], int(tokens[-1][1:], 0)
        location, base, writeback = address + literal, None, None
    else:
        transfer_registers = tokens
        body = operands.split("[", 1)[1].split("]", 1)[0]
        base_parts = [value.strip() for value in body.split(",")]
        base = base_parts[0]
        old_base = read_register(registers, base)
        offset = 0 if len(base_parts) == 1 else (
            int(base_parts[1][1:], 0) if base_parts[1].startswith("#")
            else read_register(registers, base_parts[1]))
        location = (old_base + offset) & MASK64
        post = operands.split("]", 1)[1].strip()
        writeback = location if post == "!" else (
            (old_base + int(post.lstrip(", #"), 0)) & MASK64 if post else None)
    pair = operation in ("ldp", "ldnp", "ldpsw", "ldxp", "stp", "stnp", "stxp")
    exclusive_store = operation.startswith(("stxr", "stlxr")) or operation == "stxp"
    exclusive_load = operation.startswith(("ldxr", "ldaxr")) or operation == "ldxp"
    status = transfer_registers.pop(0) if exclusive_store else None
    size = transfer_size(operation, transfer_registers[0])
    total = size * (2 if pair else 1)
    if operation.startswith("ld"):
        signed = operation.endswith(("sb", "sh", "sw"))
        values = [read_memory(memory, location + index * size, size, signed)
                  for index in range(len(transfer_registers))]
        for register, value in zip(transfer_registers, values):
            write_register(registers, register, value)
        if exclusive_load:
            monitor.update((location + index) & MASK64 for index in range(total))
    else:
        values = [read_register(registers, register) for register in transfer_registers]
        succeeds = not exclusive_store or any((location + index) & MASK64 in monitor
                                               for index in range(total))
        if status:
            write_register(registers, status, int(not succeeds))
        if succeeds:
            for index, value in enumerate(values):
                write_memory(memory, location + index * size, size, value)
        if exclusive_store:
            monitor.difference_update((location + index) & MASK64 for index in range(total))
    if writeback is not None:
        write_register(registers, base, writeback)


def instruction(t, code, address=0x4000):
    """Create the native instruction for the input bytecode at an explicit address."""
    result = t.Instruction(bytes.fromhex(code))
    result.setAddress(address)
    return result


def independent_programs(t, programs):
    """Check every input program and each intermediate state across concrete boundaries."""
    seeds = [0, 1, 0x7f, 0x80, 0x7fff, 0x8000, 0x7fffffff, 0x80000000,
             0xffffffff, 0x7fffffffffffffff, 0x8000000000000000, MASK64,
             0x0123456789abcdef, 0x80ff7f018001ff00]
    total, instructions, families = 0, 0, Counter()
    for program in programs:
        for seed_index, seed in enumerate(seeds):
            registers = {f"x{index}": (seed ^ (index * 0x0101010101010101)) & MASK64
                         for index in range(31)}
            registers.update({f"q{index}": (seed << 64) | (seed ^ (index * 0x01010101))
                              for index in range(3)})
            registers.update(x11=0x1020, x3=3)
            memory = {0x0ff0 + index: (index * 37 + seed_index * 17 + 128) & 255
                      for index in range(256)}
            memory.update({0x5000 + index: (index * 19 + seed_index * 13 + 128) & 255
                           for index in range(16)})
            owner = t.TritonContext(t.ARCH.AARCH64)
            for register, value in registers.items():
                owner.setConcreteRegisterValue(getattr(owner.registers, register), value, False)
            for start, size in ((0x0ff0, 256), (0x5000, 16)):
                owner.setConcreteMemoryAreaValue(start, bytes(memory[start + i] for i in range(size)), False)
            monitor = set()
            block = program["blocks"][0]
            for index, (assembly, code) in enumerate(zip(program["assembly"], block["code"])):
                address = block["address"] + index * 4
                step(assembly, address, registers, memory, monitor)
                current = instruction(t, code, address)
                assert owner.processing(current) == 0, program["name"]
                for register, expected in registers.items():
                    actual = owner.getConcreteRegisterValue(getattr(owner.registers, register), False)
                    assert actual == expected, (program["name"], hex(seed), assembly, register, actual, expected)
                for start, size in ((0x0ff0, 256), (0x5000, 16)):
                    actual = owner.getConcreteMemoryAreaValue(start, size, False)
                    expected = bytes(memory[start + i] for i in range(size))
                    assert actual == expected, (program["name"], hex(seed), assembly, "memory", start)
                assert owner.getConcreteRegisterValue(owner.registers.pc, False) == address + 4
                instructions += 1
                families[assembly.split()[0]] += 1
            total += 1
    return total, instructions, dict(sorted(families.items()))


def exclusive_contracts(t, programs):
    """Observe monitor persistence, source aliases and callback-failure stage boundaries."""
    codes = {program["name"]: program["blocks"][0]["code"][0] for program in programs}
    checks = 0

    def context():
        """Prepare fresh native concrete bytes and distinct source/base registers."""
        owner = t.TritonContext(t.ARCH.AARCH64)
        owner.setConcreteRegisterValue(owner.registers.x11, 0x1000, False)
        owner.setConcreteRegisterValue(owner.registers.x1, 0x8877665544332211, False)
        owner.setConcreteMemoryAreaValue(0x1000, bytes(range(16)), False)
        return owner

    owner = context()
    for name in ("ldxrb-w2", "str-w1-base", "stxr-x-fail"):
        assert owner.processing(instruction(t, codes[name])) == 0
    assert owner.getConcreteRegisterValue(owner.registers.x0, False) == 0
    assert owner.getConcreteMemoryAreaValue(0x1000, 8, False) == bytes.fromhex("1122334455667788")
    checks += 1

    owner = context()
    owner.taintRegister(owner.registers.x1)
    assert owner.processing(instruction(t, codes["ldxr-x2"])) == 0
    word = int.from_bytes(bytes.fromhex(codes["stxr-x-fail"]), "little") | (1 << 16)
    assert owner.processing(instruction(t, word.to_bytes(4, "little").hex())) == 0
    assert owner.getConcreteRegisterValue(owner.registers.x1, False) == 0
    assert not owner.isRegisterTainted(owner.registers.x1)
    assert owner.getConcreteMemoryAreaValue(0x1000, 8, False) == bytes.fromhex("1122334455667788")
    assert not owner.isMemoryTainted(t.MemoryAccess(0x1000, 8))
    checks += 1

    for failure_kind in ("store-memory", "load-register", "load-pc", "store-pc"):
        owner = context()
        load_failure = failure_kind.startswith("load-")
        if not load_failure:
            assert owner.processing(instruction(t, codes["ldxr-x2"])) == 0

        def fail_memory(_owner, _memory, _value):
            """Abort before the concrete store so the monitor clear is not reached."""
            raise RuntimeError("exclusive-memory-stop")

        def fail_register(_owner, register, _value):
            """Abort destination or PC publication at the selected exclusive stage."""
            if register.getName() == ("x2" if failure_kind == "load-register" else "pc"):
                raise RuntimeError("exclusive-register-stop")

        callback = fail_memory if failure_kind == "store-memory" else fail_register
        kind = t.CALLBACK.SET_CONCRETE_MEMORY_VALUE if failure_kind == "store-memory" else t.CALLBACK.SET_CONCRETE_REGISTER_VALUE
        owner.addCallback(kind, callback)
        try:
            owner.processing(instruction(t, codes["ldxr-x2" if load_failure else "stxr-x-fail"]))
            raise AssertionError("callback was not reached")
        except (RuntimeError, TypeError) as error:
            assert "exclusive-" in str(error), str(error)
        owner.removeCallback(kind, callback)
        assert owner.processing(instruction(t, codes["stxr-x-fail"])) == 0
        expected = 0 if failure_kind in ("store-memory", "load-pc") else 1
        assert owner.getConcreteRegisterValue(owner.registers.x0, False) == expected, failure_kind
        checks += 1
    return checks


def main():
    """Write independent native evidence without changing frozen recordings or production."""
    t, _directory = _native()
    programs = json.loads((ROOT / "rust/aarch64-memory-fixtures/programs.json").read_text(encoding="utf-8"))
    cases, instructions, families = independent_programs(t, programs)
    exclusive = exclusive_contracts(t, programs)
    receipt = dict(passed=True, independent_native_cases=cases + exclusive,
        program_cases=cases, programs=len(programs), intermediate_instruction_checks=instructions,
        exclusive_monitor_callback_contracts=exclusive, families=families,
        limit="Independent concrete byte/width/reservation models; symbolic ASTs and callback traces also have the sealed differential corpus.")
    path = ROOT / "rust/aarch64-memory-integration/native-contracts.json"
    path.write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(receipt))


if __name__ == "__main__":
    main()
