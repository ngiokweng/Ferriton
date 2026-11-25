"""Create a current F3 milestone verifier while preserving historical receipts."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Reuse F2's measured replay mechanics with F3's separate preservation boundary."""
    source = (ROOT / "rust/aarch64-controlflow-unit/verify.py").read_text(encoding="utf-8")
    for old, new in [("aarch64-controlflow", "arm32-execution"), ("aarch64_controlflow", "arm32_execution"),
                     ("AARCH64_CONTROLFLOW", "ARM32_EXECUTION"), ("AArch64 conditional execution paths", "ARM32/Thumb program execution"),
                     ("F2", "F3"), ("f2_", "f3_")]:
        source = source.replace(old, new)
    source = source.replace('for name in ("aarch64-dataflow", "ir-nop"):', 'for name in ("aarch64-controlflow", "aarch64-dataflow", "ir-nop", "arm32"):')
    source = source.replace('"recording_sealed_before_production"', '"recording_sealed_before_dispatch_wiring"')
    source = source.replace('        shutil.copytree(original / "src", target / "src", dirs_exist_ok=True)',
        '        shutil.copytree(original / "src", target / "src", dirs_exist_ok=True)\n'
        '        if (original / "data").exists():\n'
        '            shutil.copytree(original / "data", target / "data", dirs_exist_ok=True)\n'
        '        for fixture in original.glob("*-cases.json"):\n'
        '            shutil.copyfile(fixture, target / fixture.name)')
    source = source.replace('if name == "aarch64-dataflow":\n            fixture = AUDIT / "gated/aarch64-dataflow-fixtures"\n            fixture.mkdir(exist_ok=True)\n            shutil.copyfile(ROOT / "rust/aarch64-dataflow-fixtures/programs.json", fixture / "programs.json")',
        'if name in ("aarch64-dataflow", "aarch64-controlflow"):\n            fixture = AUDIT / "gated" / (name + "-fixtures")\n            fixture.mkdir(exist_ok=True)\n            shutil.copyfile(ROOT / "rust" / (name + "-fixtures/programs.json"), fixture / "programs.json")')
    source = source.replace('"rust/arm-context-core/src/execution.rs",', '"rust/arm-context-core/src/execution.rs",\n               "rust/arm-context-core/src/execution_arm32.rs", "rust/arm-context-core/src/execution_arm32_dataflow.rs",')
    (ROOT / "rust/arm32-execution-unit/verify.py").write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
