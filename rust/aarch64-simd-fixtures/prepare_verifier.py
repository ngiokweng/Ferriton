"""Seed the milestone verifier; later native supplements extend its preservation checks."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Reuse existing milestone mechanics under the new entry preservation boundary."""
    source = (ROOT / "rust/aarch64-system-unit/verify.py").read_text(encoding="utf-8")
    source = source.replace("aarch64-system", "aarch64-simd").replace("aarch64_system", "aarch64_simd").replace("AARCH64_SYSTEM", "AARCH64_SIMD")
    source = source.replace("F4h", "F4i").replace("f4h_", "f4i_").replace("target/f4h-gates", "target/f4i-gates")
    start = source.index('    initial = read(FIXTURES / "initial-recording-seal.json")')
    end = source.index('    for name, wanted in seal["sha256"].items():', start)
    source = source[:start] + source[end:]
    source = source.replace('          "native_only_supplement": supplement,\n', '')
    source = source.replace('    seal = read(FIXTURES / "recording-seal.json")', '''    seal = read(FIXTURES / "recording-seal.json")
    initial = read(FIXTURES / "initial-recording-seal.json")
    supplement = read(FIXTURES / "supplemental-recording.json")
    original_cases = (FIXTURES / "initial-cases.jsonl").read_bytes()
    assert hashlib.sha256(original_cases).hexdigest() == supplement["initial_sha256"]
    assert (UNIT / "cases.jsonl").read_bytes().startswith(original_cases)
    assert digest(FIXTURES / "initial-reference.py") == initial["sha256"]["rust/reference/aarch64_simd.py"]''')
    source = source.replace('          "before_images": len(approved), "initial_recording_sealed_before_dispatch_wiring": True,',
        '          "before_images": len(approved), "initial_recording_sealed_before_dispatch_wiring": True,\n          "native_only_supplement": supplement,')
    source = source.replace('("aarch64-memory", "arm-field",', '("aarch64-system", "aarch64-memory", "arm-field",')
    source = source.replace('if name in ("aarch64-memory",', 'if name in ("aarch64-system", "aarch64-memory",')
    source = source.replace("AArch64 system and authenticated control programs", "AArch64 native SIMD programs")
    source = source.replace('    assert coverage["passed"] and contracts["passed"]', '''    assert coverage["passed"] and contracts["passed"]
    dispatch = read(AUDIT / "dispatch-inventory.json")
    assert dispatch["passed"] and not dispatch["missing"]
    for name, wanted in dispatch["source_sha256"].items():
        assert digest(ROOT / name) == wanted, "Changed after dispatch audit: " + name''')
    source = source.replace('        "coverage": coverage, "native_contracts": contracts,',
        '        "coverage": coverage, "native_contracts": contracts,\n        "native_dispatch_inventory": dispatch,')
    start = source.index('    sources = [', source.index('def report():'))
    end = source.index('    write(AUDIT / "validation.json"', start)
    source = source[:start] + '''    sources = ["Cargo.toml", "Cargo.lock", "rust/arm-context-core/src/execution.rs",
               "rust/arm-context-core/src/execution_simd.rs", "rust/arm-context-core/tests/aarch64_simd.rs",
               "rust/research/aarch64-simd-contracts.md"]
    sources += [str(p.relative_to(ROOT)).replace("\\\\", "/") for folder in (UNIT / "src", FIXTURES)
                for p in sorted(folder.glob("*")) if p.is_file() and p.suffix in (".py", ".rs", ".json", ".jsonl")]
    sources += ["rust/reference/aarch64_simd.py", "rust/aarch64-simd-unit/Cargo.toml",
                "rust/aarch64-simd-unit/verify.py", "rust/aarch64-simd-unit/rust-anything.json"]
''' + source[end:]
    source = source.replace('    sources += ["rust/aarch64-simd-fixtures/" + name for name in (\n        "supplement.py", "initial-cases.jsonl", "initial-recording-seal.json", "supplemental-recording.json")]\n', '')
    # Each standalone invocation uses the same isolated native/bridge Python runtime.
    source = source.replace('    parser = argparse.ArgumentParser()', '''    os.environ["PYO3_PYTHON"] = sys.executable
    os.environ["PATH"] = str(ROOT / "rust/context-lea-planning/native-build/venv/Scripts") + os.pathsep + str(Path(sys.executable).parent) + os.pathsep + os.environ["PATH"]
    parser = argparse.ArgumentParser()''')
    (ROOT / "rust/aarch64-simd-unit/verify.py").write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
