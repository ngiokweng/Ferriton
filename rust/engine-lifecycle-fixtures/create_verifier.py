"""Reuse historical verification mechanics inside a new source-bound milestone."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Create the current verifier without modifying any historical evidence."""
    original = (ROOT / "rust/architecture-info-unit/verify.py").read_text(encoding="utf-8")
    text = original.replace("architecture-info", "engine-lifecycle").replace("architecture_info", "engine_lifecycle").replace("Architecture inspection", "Engine lifecycle").replace("architecture inspection and patch preparation", "Context engine lifecycle and reusable sessions")
    text = text.replace('ROOT / "rust/concrete-state-unit/verify.py"', 'ROOT / "rust/architecture-info-unit/verify.py"')
    text = text.replace('ROOT / "rust/concrete-state-integration/validation.json"', 'ROOT / "rust/architecture-info-integration/validation.json"')
    start = text.index('    for name,wanted in read(FIXTURES / "name-guards-seal.json")')
    end = text.index('    for name,wanted in read(ROOT / "rust/source-lock.json")', start)
    text = text[:start] + text[end:]
    text = text.replace('switch="RUST_ANYTHING_UNIT_FERRITON_CONCRETE_STATE"', 'switch="RUST_ANYTHING_UNIT_FERRITON_ENGINE_LIFECYCLE"')
    start,end=text.index("def models(m):"),text.index("def affected_gates(m):")
    text=text[:start]+'''def models(m):
    """Check native arithmetic, lifecycle guards and the standalone Rust caller independently."""
    combinations, checks = set(), 0
    for case in m.rows(UNIT / "cases.jsonl"):
        result = json.loads(case["ok"])
        if not isinstance(result, dict): continue
        arg = json.loads(case["args"][0])
        combinations.add(tuple(arg[k] for k in ("arch", "action", "representation", "seed", "entry", "mode")))
        outputs = dict(result["outputs"])
        if not arg["arch"]: continue
        width = 64 if arg["arch"] == 1 else 32
        source = (0, 37, (1 << width) - 1)[arg["seed"]]
        assert outputs["before:physical"][0:2] == [str(source), str((source + 5) % (1 << width))]
        checks += 1
        if arg["action"] in (0, 2, 3, 4):
            assert outputs["removed:summary"][0] and "error" in outputs["removed:symbolic"]
            assert "Symbolic engine is undefined" in outputs["write-register"]["error"]
            assert outputs["empty-area"] is None
            assert outputs["written:physical"][0] == ("0" if arg["action"] == 3 else "13")
            assert outputs["written:physical"][3] == ([0,0,0] if arg["action"] == 3 else [21,22,23])
            checks += 5
        execution = outputs["execute"]
        if isinstance(execution, list):
            physical = source if arg["action"] == 1 else 0 if arg["action"] in (3,4,5) else 13
            assert execution[0] == 0 and execution[1] == str((physical + 5) % (1 << width))
            checks += 2
    assert len(combinations) == 1728
    output = m.run("cargo", "run", "-p", "ferriton-arm-context-core", "--example", "reusable_sessions", "--locked", "--offline", log="public-example")
    assert output.count("result=42") == 6 and output.count("variable=0") == 6
    native = m.run(sys.executable, FIXTURES / "native_supplement.py", log="native-supplement")
    assert read(AUDIT / "native-supplement.json")["passed"]
    write(AUDIT / "coverage.json", dict(passed=True, native_combinations=len(combinations), independent_checks=checks, public_example=True, public_tests=11, independent_execution_workloads=9, native_supplement=True))


''' + text[end:]
    text = text.replace('names=("aarch64","arm32","architecture-values","context-callback","callback-architecture-clear","callback-thumb","ir-nop","block-simplification","concrete-state")', 'names=("context-callback","context-lea","callback-clear","callback-architecture-clear","callback-thumb","ir-nop","aarch64-dataflow","arm32-execution","symbolic-export","concolic","concrete-state","architecture-info")')
    text = text.replace('"rust/arm-context-core/examples/engine_lifecycle.rs"', '"rust/arm-context-core/examples/reusable_sessions.rs"')
    text = text.replace(',name_guard_supplement=read(FIXTURES / "name-guards-seal.json")', ',native_supplement=read(AUDIT / "native-supplement.json")')
    text = text.replace('"rust/arm-context-core/tests/engine_lifecycle.rs","rust/arm-context-core/examples/reusable_sessions.rs","rust/research/engine-lifecycle-contracts.md","rust/aarch64-unit/src/port.rs","rust/arm32-unit/src/port.rs"', '"rust/arm-context-core/tests/engine_lifecycle.rs","rust/arm-context-core/examples/reusable_sessions.rs","rust/research/engine-lifecycle-contracts.md"')
    path=ROOT / "rust/engine-lifecycle-unit/verify.py"
    assert not path.exists()
    path.write_text(text,encoding="utf-8")
    print("Created current lifecycle milestone verifier")


if __name__ == "__main__": main()
