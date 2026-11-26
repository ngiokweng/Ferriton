"""Adapt retained milestone mechanics while keeping every historical verifier immutable."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Create the current capability's preservation, replay and integration checks."""
    source = (ROOT / "rust/arm32-memory-unit/verify.py").read_text(encoding="utf-8")
    source = (source.replace("arm32-memory", "arm32-completion").replace("arm32_memory", "arm32_completion")
              .replace("ARM32_MEMORY", "ARM32_COMPLETION").replace("F4j", "F4k").replace("f4j", "f4k"))
    start = source.index('    initial_seal =')
    end = source.index('    native =', start)
    source = source[:start] + source[end:]
    source = source.replace('    native = ROOT / "rust/oracle-native/triton-pinned"', '''    initial_seal = read(FIXTURES / "initial-recording-seal.json")
    initial = (FIXTURES / "initial-cases.jsonl").read_bytes()
    assert hashlib.sha256(initial).hexdigest() == initial_seal["sha256"]["rust/arm32-completion-unit/cases.jsonl"]
    assert (UNIT / "cases.jsonl").read_bytes().startswith(initial)
    assert digest(FIXTURES / "initial-programs.json") == initial_seal["sha256"]["rust/arm32-completion-fixtures/programs.json"]
    initial_programs = read(FIXTURES / "initial-programs.json")
    assert read(FIXTURES / "programs.json")[:len(initial_programs)] == initial_programs
    native = ROOT / "rust/oracle-native/triton-pinned"''')
    source = source.replace('rust_routed_ids"] == 77', 'rust_routed_ids"] == 92')
    source = source.replace('for name in ("aarch64-simd",', 'for name in ("arm32-memory", "aarch64-simd",')
    source = source.replace('if name in ("aarch64-simd",', 'if name in ("arm32-memory", "aarch64-simd",')
    source = source.replace('"rust/arm-context-core/src/execution_arm32_completion.rs",',
                            '"rust/arm-context-core/src/execution_arm32_completion.rs", "rust/arm-context-core/src/execution_arm32_multiply.rs",')
    source = source.replace('"rust/research/arm32-completion-contracts.md"',
        '"rust/research/arm32-completion-stack-contracts.md", "rust/research/arm32-completion-dsp-contracts.md"')
    source = source.replace('ARM32/Thumb packet memory and exclusive updates', 'ARM32 stack, table dispatch and DSP programs')
    source = source.replace('initial_corpus_and_supplement_are_immutable_prefixes=True', 'initial_native_recording_unchanged=True')
    source = source.replace('target/f4k-gates', 'target/f4j-gates')
    # All subprocesses, including focused development runs, use the pinned native runtime.
    source = source.replace('    if args[0] == "rust-anything":', '''    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    if args[0] == "rust-anything":''')
    (ROOT / "rust/arm32-completion-unit/verify.py").write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
