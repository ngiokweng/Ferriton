"""Append native stack-return, IT and complete table-dispatch programs without editing results."""

import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
HERE = Path(__file__).resolve().parent
UNIT = ROOT / "rust/arm32-completion-unit"
AUDIT = ROOT / "rust/arm32-completion-integration"
sys.path.insert(0, str(ROOT / "target/f4f-tools"))
from keystone import Ks, KS_ARCH_ARM, KS_MODE_ARM, KS_MODE_THUMB


def main():
    """Record new native inputs separately; retain the complete initial corpus as a byte prefix."""
    assert not (HERE / "initial-recording-seal.json").exists()
    for source, target in ((HERE / "recording-seal.json", HERE / "initial-recording-seal.json"),
                           (HERE / "programs.json", HERE / "initial-programs.json"),
                           (UNIT / "cases.jsonl", HERE / "initial-cases.jsonl")):
        shutil.copyfile(source, target)
    programs = json.loads((HERE / "programs.json").read_text(encoding="utf-8"))
    first = len(programs)

    def block(assembly, thumb, address):
        """Assemble one input-only block, retaining exact instruction boundaries."""
        assembler = Ks(KS_ARCH_ARM, KS_MODE_THUMB if thumb else KS_MODE_ARM)
        instructions = []
        for statement in assembly.split(";"):
            data, _ = assembler.asm(statement.strip(), address)
            assert data
            instructions.append(bytes(data).hex())
            address += len(data)
        return instructions

    for thumb in (False, True):
        arch = "thumb" if thumb else "arm"
        assembly = "push {r0, r1, r4, lr}; smlatt r2, r0, r1, r4; str r2, [r11]; pop {r0, r1, r4, pc}"
        programs.append(dict(name=f"{arch}-stack-return", thumb=thumb, assembly=assembly,
            blocks=[dict(address=0x4000, code=block(assembly, thumb, 0x4000)),
                    dict(address=0x5000, code=block("add r2, r2, #1", False, 0x5000))]))
    for mnemonic in ("push {r0, r1}", "pop {r0, r1}", "ldm r11!, {r0, r1}", "stm r11!, {r0, r1}"):
        # Assemble IT with its consumer so the conditional Thumb encoding is emitted.
        consumer = mnemonic.split(" ", 1)
        data, _ = Ks(KS_ARCH_ARM, KS_MODE_THUMB).asm("it eq; " + consumer[0] + "eq " + consumer[1], 0x4000)
        programs.append(dict(name="thumb-it-" + consumer[0], thumb=True, assembly=mnemonic,
            blocks=[dict(address=0x4000, code=[bytes(data[:2]).hex(), bytes(data[2:]).hex()])]))
    for assembly, name in (("ldm r11, {r0, r11}", "arm-ldm-base-overlap"),
                           ("stm r11, {r0, r11}", "arm-stm-base-overlap"),
                           ("push {r0, pc}", "arm-push-pc")):
        programs.append(dict(name=name, thumb=False, assembly=assembly,
            blocks=[dict(address=0x4000, code=block(assembly, False, 0x4000))]))
    for name in ("tbb", "tbh"):
        # Zero the index separately; each table entry branches four bytes beyond the instruction.
        assembly = f"mov r0, #2; str{'b' if name == 'tbb' else 'h'} r0, [r11]; mov r3, #0; {name} [r11, r3{' , lsl #1' if name == 'tbh' else ''}]"
        codes = block(assembly, True, 0x4000)
        target = 0x4000 + sum(len(bytes.fromhex(code)) for code in codes) + 4
        programs.append(dict(name=f"thumb-{name}-dispatch", thumb=True, assembly=assembly,
            blocks=[dict(address=0x4000, code=codes),
                    dict(address=target, code=block("add r2, r2, #1; str r2, [r11, #4]", True, target))]))
    programs.append(dict(name="thumb-adr-unaligned-pc", thumb=True, assembly="nop; adr r2,#8",
        blocks=[dict(address=0x4000, code=["00bf", "02a2"])]))
    (HERE / "programs.json").write_text(json.dumps(programs, indent=2) + "\n", encoding="utf-8")
    inputs = []
    for program in range(first, len(programs)):
        for entry in range(6):
            for seed in range(8):
                inputs.append(dict(program=program, seed=seed, modes=seed, entry=entry, hook=0))
        for hook in range(1, 13):
            for entry in (0, 4):
                inputs.append(dict(program=program, seed=7, modes=2, entry=entry, hook=hook))
    path = HERE / "supplemental-inputs.jsonl"
    path.write_text("".join(json.dumps(dict(fn="scenario", args=[json.dumps(arg, separators=(",", ":"))])) + "\n" for arg in inputs), encoding="utf-8")
    target = AUDIT / "supplement-record"
    target.mkdir(exist_ok=True)
    shutil.copyfile(UNIT / "rust-anything.json", target / "rust-anything.json")
    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    tool = ROOT / "rust/context-lea-integration/tool-target/debug/rust-anything.exe"
    result = subprocess.run([str(tool), "record", str(target), "--count", "0", "--inputs", str(path)], capture_output=True, text=True)
    (AUDIT / "supplement-record.log").write_text(result.stdout + result.stderr, encoding="utf-8")
    assert result.returncode == 0, result.stderr
    extra = (target / "cases.jsonl").read_bytes()
    cases = [json.loads(line) for line in extra.decode("utf-8").split("\n") if line]
    assert len(cases) == len(inputs) and all("ok" in case for case in cases)
    with (UNIT / "cases.jsonl").open("ab") as stream:
        stream.write(extra)
    spec = importlib.util.spec_from_file_location("completion_characterize", HERE / "characterize.py")
    helper = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(helper)
    helper.main()
    receipt = dict(added_programs=len(programs)-first, added_cases=len(cases),
        initial_cases_sha256=hashlib.sha256((HERE / "initial-cases.jsonl").read_bytes()).hexdigest(),
        corpus_prefix_unchanged=(UNIT / "cases.jsonl").read_bytes().startswith((HERE / "initial-cases.jsonl").read_bytes()))
    (HERE / "supplemental-recording.json").write_text(json.dumps(receipt, indent=2) + "\n", encoding="utf-8")
    print(receipt)


if __name__ == "__main__":
    main()
