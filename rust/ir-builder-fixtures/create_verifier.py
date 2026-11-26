"""Create the module verifier by reusing retained replay mechanics unchanged."""

from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def main():
    """Give this module independent preservation, models and integration receipts."""
    target = ROOT / "rust/ir-builder-unit/verify.py"
    assert not target.exists()
    text = (ROOT / "rust/explicit-callback-unit/verify.py").read_text(encoding="utf-8")
    text = text.replace("explicit-callback", "ir-builder").replace("explicit_callback", "ir_builder")
    text = text.replace("Explicit concrete callbacks and lazy inputs", "Complete ARM IR-builder module")
    text = text.replace('ROOT / "rust/memory-image-unit/verify.py"', 'ROOT / "rust/explicit-callback-unit/verify.py"')
    text = text.replace('ROOT / "rust/memory-image-integration/validation.json"', 'ROOT / "rust/explicit-callback-integration/validation.json"')
    text = text.replace("RUST_ANYTHING_UNIT_FERRITON_EXPLICIT_CALLBACK", "RUST_ANYTHING_UNIT_FERRITON_IR_BUILDER")
    start, end = text.index("def models(m):"), text.index("def affected_gates(m):")
    text = text[:start] + '''def models(m):
    """Check cleanup and arithmetic independently of the port and execute public callers."""
    seal = read(FIXTURES / "recording-seal.json")
    cases = m.rows(UNIT / "cases.jsonl")
    assert len(cases) == seal["cases"] and seal["native_repeats"] >= 2
    checks = programs = valid = 0
    combinations = set()
    for case in cases:
        result = json.loads(case["ok"])
        if result == "invalid request": continue
        valid += 1
        arg = json.loads(case["args"][0])
        combinations.add(tuple(arg[k] for k in ("arch", "mode", "seed", "path", "entry", "hook", "shape")))
        rows = dict(result["outputs"])
        if rows.get("pre", False) is None and "after-pre" in rows:
            snapshot = rows["after-pre"]
            assert all(snapshot[key] == [] for key in ("reads", "writes", "loads", "stores", "immediates", "expressions"))
            assert snapshot["taken"] and len(snapshot["undefined"]) == 1
            assert snapshot["leas"][0][1] == "5" and snapshot["leas"][1] is not None and snapshot["leas"][2] is None
            assert snapshot["address"] == str(0x5000 if arg["shape"] == 1 else 0x6000 if arg["hook"] == 1 else 0x4000)
            checks += 11
        if "custom" in rows and isinstance(rows["custom"], str):
            bits = 64 if arg["arch"] == 0 else 32
            value = 37 if arg["seed"] < 2 else (1 << bits) - 1
            expected = (value + 5) % (1 << bits)
            assert rows["custom"] == str(expected)
            checks += 1
            if "consumer" in rows and isinstance(rows["consumer"], list):
                assert rows["consumer"][:2] == [0, str((expected + 1) % (1 << bits))]
                programs += 1
                checks += 2
        if rows.get("post", False) is None and arg["mode"] in (1, 3):
            snap = rows["after-post"]
            assert all(e[4][3] for e in snap["expressions"])
            for key in ("reads", "writes", "loads", "stores", "immediates"):
                assert all(e[2] is not None and e[2][3] for e in snap[key])
            assert all(n is None or n[3] for n in snap["leas"])
            checks += 7
        if arg["path"] == 6:
            guard = {"error":"Context::checkIrBuilder(): IR builder is undefined, you should define an architecture first."}
            assert rows["pre"] == rows["post"] == guard
            checks += 2
        if "block" in rows and arg["shape"] == 2:
            assert rows["block"] == {"error":"IrBuilder::buildSemantics(): Do not add instructions in a block after a branch instruction."}
            assert rows["built"][1]["expressions"] == []
            checks += 2
    assert len(combinations) == seal["combinations"]
    output = m.run("cargo", "run", "-p", "ferriton-arm-context-core", "--example", "custom_ir", "--locked", "--offline", log="public-example")
    assert output.count("result=43") == 3, output
    tests = (ROOT / "rust/arm-context-core/tests/ir_builder.rs").read_text(encoding="utf-8")
    write(AUDIT / "coverage.json", dict(passed=True, native_cases=len(cases), valid_cases=valid, combinations=len(combinations), native_repeats=seal["native_repeats"], independent_checks=checks, native_execution_workloads=programs, public_tests=tests.count("#[test]"), public_execution_workloads=3, public_example=True))


''' + text[end:]
    start = text.index('    names=(', text.index('def affected_gates'))
    end = text.index('\n    results={}', start)
    text = text[:start] + '    names=("ir-nop","aarch64-dataflow","arm32-execution","context-lea","context-callback","engine-lifecycle","instruction-expression","instruction-memory-write","symbolic-allocation","ast-foundation")' + text[end:]
    text = text.replace("tests/ir_builders.rs", "tests/ir_builder.rs").replace("examples/lazy_inputs.rs", "examples/custom_ir.rs")
    target.write_text(text, encoding="utf-8")


if __name__ == "__main__":
    main()
