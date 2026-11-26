"""Create ADR-136 verification without modifying historical migration evidence."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Reuse sealed replay mechanics with this capability's independent assertions."""
    original = (ROOT / "rust/memory-image-unit/verify.py").read_text(encoding="utf-8")
    text = original.replace("memory-image", "explicit-callback").replace("memory_image", "explicit_callback")
    text = text.replace("Sparse memory images and range invalidation", "Explicit concrete callbacks and lazy inputs")
    text = text.replace('ROOT / "rust/engine-lifecycle-unit/verify.py"', 'ROOT / "rust/memory-image-unit/verify.py"')
    text = text.replace('ROOT / "rust/engine-lifecycle-integration/validation.json"', 'ROOT / "rust/memory-image-integration/validation.json"')
    text = text.replace("RUST_ANYTHING_UNIT_FERRITON_MEMORY_IMAGE", "RUST_ANYTHING_UNIT_FERRITON_EXPLICIT_CALLBACK")
    start = text.index('    initial = read(FIXTURES / "initial-recording-seal.json")')
    end = text.index('    for name,wanted in read(ROOT / "rust/source-lock.json")', start)
    text = text[:start] + text[end:]
    start, end = text.index("def models(m):"), text.index("def affected_gates(m):")
    text = text[:start] + '''def models(m):
    """Validate the frozen domain and execute an independently checked public caller."""
    seal = read(FIXTURES / "recording-seal.json")
    cases = m.rows(UNIT / "cases.jsonl")
    assert len(cases) == seal["cases"] and seal["native_repeats"] >= 2
    valid = [row for row in cases if json.loads(row["ok"]) != "invalid request"]
    assert valid
    output = m.run("cargo", "run", "-p", "ferriton-arm-context-core", "--example", "lazy_inputs", "--locked", "--offline", log="public-example")
    assert output.count("result=42") == 3, output
    test_source = (ROOT / "rust/arm-context-core/tests/explicit_callbacks.rs").read_text(encoding="utf-8")
    write(AUDIT / "coverage.json", dict(passed=True, native_cases=len(cases), valid_cases=len(valid), native_repeats=seal["native_repeats"], public_example=True, execution_workloads=3, public_tests=test_source.count("#[test]")))


''' + text[end:]
    start = text.index('    names=(', text.index('def affected_gates'))
    end = text.index('\n    results={}', start)
    text = text[:start] + '    names=("context-callback","context-lea","concrete-state","concretization-controls","engine-lifecycle")' + text[end:]
    text = text.replace(',native_supplement=read(AUDIT / "native-supplement.json")', '')
    text = text.replace('"rust/arm-context-core/examples/explicit_callback.rs"', '"rust/arm-context-core/examples/lazy_inputs.rs"')
    text = text.replace('"rust/arm-context-core/tests/explicit_callback.rs"', '"rust/arm-context-core/tests/explicit_callbacks.rs"')
    target = ROOT / "rust/explicit-callback-unit/verify.py"
    assert target.parent.exists(), "Bridge the unit before generating its verifier"
    assert not target.exists(), "The current verifier is handwritten after generation"
    target.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
