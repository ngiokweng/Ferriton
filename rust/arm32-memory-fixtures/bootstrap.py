"""Preserve entry evidence and prepare a native packet-memory characterization seam."""

import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/arm32-memory-integration"


def convert(text):
    """Rename copied verification mechanics without modifying retained artifacts."""
    return text.replace("arm32-integer", "arm32-memory").replace("arm32_integer", "arm32_memory").replace("ARM32_INTEGER", "ARM32_MEMORY").replace("F4e", "F4j").replace("f4e_", "f4j_")


def main():
    """Snapshot shared files and install a memory-aware native observation adapter."""
    AUDIT.mkdir(exist_ok=True)
    approved = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/execution_arm32.rs",
                "rust/MAP.md", "rust/HANDOFF.md", "rust/DECISIONS.md",
                "rust/delivery-plan.md", "rust/semantics-plan.md", "rust/GLOSSARY.md"]
    if not (AUDIT / "baseline.json").exists():
        names = subprocess.check_output(["git", "ls-files", "--cached", "--others", "--exclude-standard"], cwd=ROOT).decode().splitlines()
        names = [n for n in names if not n.startswith(("rust/arm32-memory-", "rust/research/arm32-memory-", "rust/reference/arm32_memory.py"))
                 and not any(s in n for s in ("/target/", "/gate-target/", "/tool-target/", "/cache-before/")) and (ROOT / n).is_file()]
        files = {n: hashlib.sha256((ROOT / n).read_bytes()).hexdigest() for n in names}
        for name in approved:
            target = AUDIT / "before" / name
            target.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, target)
        (AUDIT / "baseline.json").write_text(json.dumps(dict(approved=approved, files=files), indent=2) + "\n", encoding="utf-8")
    reference = ROOT / "rust/reference/arm32_memory.py"
    source = convert((ROOT / "rust/reference/arm32_integer.py").read_text(encoding="utf-8"))
    source = source.replace('0 <= arg["hook"] < 9', '0 <= arg["hook"] < 13')
    source = source.replace('hook == 3 and register.getName() == "r14"', 'hook == 3 and register.getName() == "r2"')
    source = source.replace('    if hook:\n        for callback', '''    def memory_read(owner, memory):
        nonlocal fired
        trace.append(["read-memory", str(memory.getAddress()), memory.getSize()])
        if hook == 9 and not fired:
            fired = True
            raise RuntimeError("memory-read-stop")
        if hook == 10 and not fired:
            fired = True
            owner.setConcreteMemoryValue(memory.getAddress(), 0xab, False)
            owner.taintMemory(memory.getAddress())

    def memory_write(owner, memory, value):
        nonlocal fired
        trace.append(["write-memory", str(memory.getAddress()), memory.getSize(), str(value)])
        if hook == 11 and not fired:
            fired = True
            raise RuntimeError("memory-write-stop")
        if hook == 12 and not fired:
            fired = True
            owner.setConcreteRegisterValue(owner.registers.r11, 0x1010, False)

    if hook:
        ctx.addCallback(t.CALLBACK.GET_CONCRETE_MEMORY_VALUE, memory_read)
        ctx.addCallback(t.CALLBACK.SET_CONCRETE_MEMORY_VALUE, memory_write)
        for callback''')
    source = source.replace('    ctx.setThumb(_programs()', '''    ctx.setConcreteMemoryAreaValue(0x0ff0, bytes((i * 37 + arg["seed"] * 17 + 128) & 255 for i in range(96)), False)
    if mode not in (0, 5):
        for offset in range(0, 32, 4):
            ctx.symbolizeMemory(t.MemoryAccess(0x1000 + offset, 4), f"memory-{offset}")
    if mode in (2, 4, 7):
        for offset in (0, 3, 7, 15, 24, 31):
            ctx.taintMemory(0x1000 + offset)
    ctx.setThumb(_programs()''')
    source = source.replace('ctx.getConcreteMemoryAreaValue(0x1000, 8, False).hex()', '''ctx.getConcreteMemoryAreaValue(0x0ff0, 96, False).hex(),
            "memory_taint": [ctx.isMemoryTainted(0x0ff0 + i) for i in range(96)],
            "memory_ast": [_node(ctx.getMemoryAst(t.MemoryAccess(0x1000 + i, 4))) for i in range(0, 32, 4)]''')
    reference.write_text(source, encoding="utf-8")
    for name in ("setup.py", "characterize.py", "devcheck.py"):
        source = convert((ROOT / "rust/arm32-integer-fixtures" / name).read_text(encoding="utf-8"))
        (HERE / name).write_text(source, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    source = path.read_text(encoding="utf-8")
    row = "| F4j: ARM32/Thumb packet memory and exclusive updates | Claimed by `codex-f4j-2026-11-25` | [Acceptance and impact](arm32-memory-plan.md). |\n"
    if row not in source:
        path.write_text(source.replace("| F4 remaining ARM execution coverage |", row + "| F4 remaining ARM execution coverage |", 1), encoding="utf-8")


if __name__ == "__main__":
    main()
