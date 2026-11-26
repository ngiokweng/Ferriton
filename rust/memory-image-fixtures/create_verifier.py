"""Create a new milestone verifier while preserving historical verification code."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Reuse established mechanics with current assertions and an independent range model."""
    original = (ROOT / "rust/engine-lifecycle-unit/verify.py").read_text(encoding="utf-8")
    text = original.replace("engine-lifecycle", "memory-image").replace("engine_lifecycle", "memory_image").replace("reusable_sessions", "memory_image")
    text = text.replace("Context engine lifecycle and reusable sessions", "Sparse memory images and range invalidation")
    text = text.replace('ROOT / "rust/architecture-info-unit/verify.py"', 'ROOT / "rust/engine-lifecycle-unit/verify.py"')
    text = text.replace('ROOT / "rust/architecture-info-integration/validation.json"', 'ROOT / "rust/engine-lifecycle-integration/validation.json"')
    text = text.replace('"RUST_ANYTHING_UNIT_FERRITON_ENGINE_LIFECYCLE"', '"RUST_ANYTHING_UNIT_FERRITON_MEMORY_IMAGE"')
    start, end = text.index("def models(m):"), text.index("def affected_gates(m):")
    text = text[:start] + '''def models(m):
    """Check native sparse membership using an independent wrapping-address model."""
    combinations, checks = set(), 0
    for case in m.rows(UNIT / "cases.jsonl"):
        result = json.loads(case["ok"])
        if not isinstance(result, dict): continue
        arg = json.loads(case["args"][0])
        combinations.add(tuple(arg[k] for k in ("arch", "base", "length", "state", "entry", "hook")))
        outputs = dict(result["outputs"])
        if not arg["arch"]: continue
        base = (0x4000, 0, (1 << 64) - 3)[arg["base"]]
        length = (0, 1, 3, 64, 65, 96, 129)[arg["length"]]
        mask = (1 << 64) - 1
        for label in ("before", "hole", "cleared", "reloaded"):
            memory = {int(a):b for a,b in outputs[label + ":map"]}
            expected = [all(((address+i)&mask) in memory for i in range(n)) for address,n in ((base,length),(base,0),((base+length)&mask,1),((base+1)&mask,max(length-2,0)))]
            assert outputs[label + ":defined"] == expected
            assert outputs[label + ":read"] == [memory.get((base+i)&mask,0) for i in range(min(length+2,8))]
            assert outputs[label + ":exclusive"] is True
            checks += 3
        assert outputs["cleared:map"] == [] or length == 0
        if arg["state"] in (1,2,3):
            assert outputs["cleared:symbolic"] == outputs["before:symbolic"]
            assert outputs["cleared:taint"] is True
            checks += 2
        if arg["state"] == 4:
            assert outputs["cleared:symbolic"]["error"].startswith("Context::checkSymbolic()")
            checks += 1
        committed = 2 if arg["hook"] == 2 and length >= 3 else length
        expected = {int(a):b for a,b in outputs["cleared:map"]}
        expected.update({((base+i)&mask):(i*17)%256 for i in range(committed)})
        assert {int(a):b for a,b in outputs["reloaded:map"]} == expected
        if arg["hook"] == 2 and length >= 3:
            assert outputs["reload"] == {"error":"image write stopped"}
        elif arg["state"] == 4 and length:
            assert outputs["reload"]["error"].startswith("Context::checkSymbolic()")
        else:
            assert outputs["reload"] is None
        checks += 2
    assert len(combinations) == 2520
    m.run(sys.executable, FIXTURES / "native_supplement.py", log="native-supplement")
    assert read(AUDIT / "native-supplement.json")["passed"]
    write(AUDIT / "coverage.json", dict(passed=True, native_combinations=len(combinations), independent_checks=checks, public_tests=6, execution_workloads=6, native_supplement=True))


''' + text[end:]
    start = text.index('    names=(', text.index('def affected_gates'))
    end = text.index('\n    results={}', start)
    text = text[:start] + '    names=("context-callback","context-lea","context-disassembly","memory-disassembly","block-disassembly","concretization-controls","memory-concretization","block-simplification","concrete-state","engine-lifecycle")' + text[end:]
    text = text.replace(',integrity_repair=read(AUDIT / "integrity-repair.json")', '')
    anchor = '    for name,wanted in read(FIXTURES / "generated-bindings-seal.json").items():assert digest(ROOT / name)==wanted,name\n'
    text = text.replace(anchor, anchor + '''    initial = read(FIXTURES / "initial-recording-seal.json")
    images = {"rust/reference/memory_image.py":"initial-reference.py", "rust/memory-image-unit/recorded-from.json":"initial-recorded-from.json"}
    for name,wanted in initial["sha256"].items():
        assert digest(FIXTURES / images[name] if name in images else ROOT / name)==wanted,name
    assert (UNIT / "cases.jsonl").read_bytes()==(FIXTURES / "initial-cases.jsonl").read_bytes()
    for name,wanted in read(FIXTURES / "supplement-seal.json").items():assert digest(ROOT / name)==wanted,name
''')
    (ROOT / "rust/memory-image-unit/verify.py").write_text(text, encoding="utf-8")
    seal_source = (ROOT / "rust/engine-lifecycle-fixtures/seal_bindings.py").read_text(encoding="utf-8")
    (ROOT / "rust/memory-image-fixtures/seal_bindings.py").write_text(seal_source.replace("engine-lifecycle", "memory-image"), encoding="utf-8")


if __name__ == "__main__":
    main()
