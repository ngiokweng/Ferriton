"""Record native executable image replacement and compare its binding-free caller."""

import hashlib
import json
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
AUDIT = ROOT / "rust/memory-image-integration"


def native():
    """Execute two independently checked image versions on all three native targets."""
    sys.path.insert(0, str(ROOT / "rust/reference"))
    from memory_image import _observers
    from aarch64_dataflow import _native
    t, _ = _native()
    ranges, _, _ = _observers()
    lines = []
    for name, arch, thumb, codes in (
        ("Aarch64", t.ARCH.AARCH64, False, (0x91001401, 0x91001801)),
        ("Arm32", t.ARCH.ARM32, False, (0xe2801005, 0xe2801006)),
        ("Arm32", t.ARCH.ARM32, True, (0x1d41, 0x1d81)),
    ):
        owner = t.TritonContext(arch)
        owner.setThumb(thumb)
        source = owner.getRegister("x0" if arch == t.ARCH.AARCH64 else "r0")
        result = owner.getRegister("x1" if arch == t.ARCH.AARCH64 else "r1")
        owner.setConcreteRegisterValue(source, 37, False)
        for iteration, opcode in enumerate(codes):
            code = opcode.to_bytes(2 if thumb else 4, "little")
            owner.setConcreteMemoryAreaValue(0x4000, code + bytes(96 - len(code)), False)
            assert ranges.range(owner, "defined", 0x4000, 96)
            decoded = owner.disassembly(0x4000, 1)
            inst = t.Instruction(code)
            inst.setAddress(0x4000)
            assert owner.processing(inst) == 0
            value = owner.getConcreteRegisterValue(result, False)
            assert value == 37 + 5 + iteration
            ranges.range(owner, "clear", 0x4000, 96)
            assert not ranges.range(owner, "defined", 0x4000, 96)
            assert owner.disassembly(0x4000, 1) == []
            lines.append(f"{name} thumb={str(thumb).lower()} pass={iteration} result={value} decoded={len(decoded)} cleared=true")
    return lines


def main():
    """Seal repeated native observations, or check the Rust caller against their exact bytes."""
    seal = HERE / "program-seal.json"
    if "--record" in sys.argv:
        assert not seal.exists()
        first = native()
        assert native() == first
        seal.write_text(json.dumps(dict(lines=first, native_repeats=2, sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest()), indent=2) + "\n", encoding="utf-8")
        print("Recorded six native image execution workloads twice", flush=True)
        return
    saved = json.loads(seal.read_text(encoding="utf-8"))
    assert hashlib.sha256(Path(__file__).read_bytes()).hexdigest() == saved["sha256"]
    assert native() == native() == saved["lines"]
    result = subprocess.run(["cargo", "run", "-p", "ferriton-arm-context-core", "--example", "memory_image", "--locked", "--offline"], cwd=ROOT, capture_output=True, text=True, encoding="utf-8")
    (AUDIT / "public-example.log").write_text(result.stdout + result.stderr, encoding="utf-8")
    assert result.returncode == 0, result.stderr
    assert result.stdout.splitlines() == saved["lines"], result.stdout
    (AUDIT / "native-supplement.json").write_text(json.dumps(dict(passed=True, execution_workloads=6, native_repeats=2, exact_public_output=True, lines=saved["lines"]), indent=2) + "\n", encoding="utf-8")
    print("Six native/Rust image execution workloads match", flush=True)


if __name__ == "__main__":
    main()
