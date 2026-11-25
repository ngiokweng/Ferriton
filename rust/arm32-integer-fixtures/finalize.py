"""Publish the single integer capability only from complete fresh milestone evidence."""

import hashlib
import importlib.util
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/arm32-integer-integration"


def main():
    """Verify receipts and source pins, then update the claim and continuation documents."""
    receipt = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert receipt["passed"] and receipt["gate"]["passed"]
    assert all(v["passed"] for v in receipt["workspace"].values())
    assert all(v["passed"] for v in receipt["affected_gates"].values())
    assert len(receipt["shadows"]) == 4 and all(v["mismatches"] == 0 for v in receipt["shadows"].values())
    assert receipt["coverage"]["passed"] and receipt["native_contracts"]["passed"]
    for name, wanted in receipt["source_sha256"].items():
        assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted, name
    cases, retained, bench = receipt["cases"], receipt["retained"], receipt["bench"][0]
    evidence = f"""All {cases:,} new recorded cases match; gate passes {len(receipt['gate']['checks'])}/12.
Four shadow modes have zero mismatches. All {retained['adapters']} retained
adapters freshly match {retained['cases']:,} native/Rust cases; all eight affected
F1/F2/F3/F4a-d/NOP gates pass. The measured map has
{receipt['map_adapters']} adapters/{cases + retained['cases']:,} cases with unchanged recording source pins.
Eight new public workload tests, seven logical/shift tests and one transport
test join {receipt['workspace']['tests']['passed_tests']:,} passing workspace tests.
Workspace fmt, locked offline all-target check, warnings-denied Clippy and
debug/release builds pass. Isolated characterization fixtures average
{bench['original_ns']/1000:.3f} us native versus {bench['rust_ns']/1000:.3f} us Rust,
{bench['speedup']:.2f}x including setup, observations, JSON, traversal and bridge.
This measures the fixture, not application speed."""
    capability = """Existing binding-free owner/scoped Instruction/BasicBlock processing and
prepared-semantics APIs now execute ARM32/Thumb scalar AND/BIC/EOR/ORR/ORN/MVN,
TST/TEQ, ASR/ROR/RRX/CLZ, ADC/SBC/RSB/RSC, MUL/MLA/MLS,
SMULL/UMULL/SMLAL/UMLAL and SDIV/UDIV. Existing LSL/LSR and ADD/SUB remain
integrated. Public ARM and Thumb programs load symbolic/tainted values,
mix/shift, multiply/divide and store results without Python.

Preserve native conditional ITEs, flag order, callback staging and completed
partial effects. MLA/MLS omit accumulator taint; long products publish low
then high before spreading taint. Native raw-PC readers, ORN's condition
snapshot, RRX carry-taint rule, zero-divisor ITEs, 96-bit multiplication trees
and expression comments remain exact. Existing safe-borrow, malformed-operand
and migration-domain diagnostics remain explicit. No production dependency
or unsafe code is added. No new public entry point is needed."""
    remaining = """F1-F3 and F4a-F4e are delivered. General bitfields, further ARM32 scalar/DSP
handlers, remaining memory handlers and SIMD remain open. Solver/LLVM,
active lifecycle/suspended aliases and new targets remain open.
Whole-library migration is incomplete. Continue with one coherent workload
capability under ADR-112 and rust-anything, keeping related handlers together."""
    checkpoint = f"""# F4e: ARM32/Thumb integer programs

Complete under ADR-120, 2026-11-25; claim `codex-f4e-2026-11-25` is done.

## Public capability

{capability}

Production: `arm-context-core/src/execution_arm32_logical.rs`,
`execution_arm32_multiply.rs`, ARM32 dispatch/validation and existing arithmetic
helpers. [Public tests](../arm-context-core/tests/arm32_integer.rs).

## Fresh evidence

{evidence}

[Validation](../arm32-integer-integration/validation.json) |
[Gate](../arm32-integer-integration/gate.json) |
[Retained corpora](../arm32-integer-integration/retained.json) |
[Affected gates](../arm32-integer-integration/affected-gates.json) |
[Coverage](../arm32-integer-integration/coverage.json) |
[Native contracts](../arm32-integer-integration/native-contracts.json) |
[Measured map](../arm32-integer-integration/PORT_MAP.md) |
[Preservation](../arm32-integer-integration/preservation.json).

## Oracle and finite coverage

All 223 input-only programs succeed in pinned native Triton
`0ff0315021c416995e169334b25eb84f818caaeb`. Native observations repeat exactly
and are sealed before production dispatch wiring. The corpus has 16,948
structured requests and 211 generated invalid requests, covering 25 new native
handler IDs. ARM register/decorated/modified-immediate/S forms, conditional
execution, compact and wide Thumb forms, IT consumers, overlapping operands,
edge shift counts and divisors compose into caller programs. Only forms
decoded to the declared native scalar handlers are included.

Independent native models check 512 carry/reverse arithmetic cases,
576 multiply/long-accumulate/divide cases and 144 shift boundaries.
Public Rust tests independently model arithmetic and run symbolized/tainted
load/mix/multiply/divide/store programs in ARM and Thumb. They also cover
scoped prepared blocks, paired-write failures, flag-write failures, source
overlap and distinct accumulator/carry taint.

The full-state corpus compares ASTs, effects, concrete/symbolic/taint/path
state, callbacks, modes, replacement roots and reentry/failures. Prepared
block routes use the source-derived IrBuilder loop around actual native
handlers because Python exposes no corresponding overload. Native and Rust
share input bytecode and serializers, not computed expected results.
ADR-029 preserves equivalent-key effect membership without pointer ordering.
Arbitrary prepared graph edits, unsupported packed/DSP forms, graph/destructor
lifetimes and every possible input are outside this finite evidence.

Historical sources, observations, bindings and receipts retain entry bytes
or exact before-images. Regenerated historical caches are restored from saved
entry bytes. No known difference, tolerance, gate waiver or activation occurs.
Primary sources: [logical/shift contracts](../research/arm32-integer-logical-contracts.md)
and [arithmetic/multiply contracts](../research/arm32-integer-arithmetic-contracts.md).

## Reproduce

```powershell
$f4ePythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f4ePythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f4ePythonRoot/python.exe"
& "$f4ePythonRoot/python.exe" rust/arm32-integer-fixtures/native_contracts.py
& "$f4ePythonRoot/python.exe" rust/arm32-integer-fixtures/coverage.py
& "$f4ePythonRoot/python.exe" rust/arm32-integer-unit/verify.py
```

Individual verifier phases accept `--phase`. Keep compilation and DLL-loaded
checks in separate processes. Locked offline workspace checks cover the
unit-local lockfile warning. Preserve historical verifier receipts.

## Remaining scope

{remaining}
"""
    (ROOT / "rust/arm32-integer-unit/CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/DECISIONS.md"
    source = path.read_text(encoding="utf-8")
    assert "## ADR-120:" not in source
    path.write_text(source + f"""\n## ADR-120: Deliver ARM32/Thumb integer programs

Status: accepted and implemented (2026-11-25).

Context: The user continued rust-anything after F4d and explicitly requested
larger migration units. This capability groups 25 related scalar handlers,
their shared flags/conditional state and caller workloads in one delivery.

Decision: {capability}

{evidence}

[Checkpoint](arm32-integer-unit/CHECKPOINT.md) |
[Validation](arm32-integer-integration/validation.json).
The checkpoint states exact oracle, finite coverage and preservation boundaries.

Consequences: {remaining}
""", encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    source = path.read_text(encoding="utf-8")
    source = source.replace("| F4e: ARM32/Thumb integer programs | Claimed by `codex-f4e-2026-11-25` | [Acceptance, dependencies and test impact](arm32-integer-plan.md). |",
        "| F4e: ARM32/Thumb integer programs | Done, ADR-120; `codex-f4e-2026-11-25` | [Public workloads and validation](arm32-integer-unit/CHECKPOINT.md). |", 1)
    source = source.replace("Open after F4d", "Open after F4e", 1)
    source = source.replace("ADR-119 is the latest completed implementation checkpoint.",
        f"ADR-120 is the latest completed implementation checkpoint.\n\n{evidence}\n\n[Current checkpoint](arm32-integer-unit/CHECKPOINT.md).\n\n{remaining}\n\nThe following ADR-119 results are historical.", 1)
    source = source.replace("[Current checkpoint](aarch64-comparison-unit/CHECKPOINT.md)", "[Previous checkpoint](aarch64-comparison-unit/CHECKPOINT.md)", 1)
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    source = path.read_text(encoding="utf-8").replace("## Active handoff: F4d", "## Previous handoff: F4d", 1)
    current = f"""## Active handoff: F4e complete (ADR-120, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
F4e is complete under `codex-f4e-2026-11-25`.
[Checkpoint](arm32-integer-unit/CHECKPOINT.md) |
[Validation](arm32-integer-integration/validation.json).

{evidence}

{remaining}

Reproduce with `arm32-integer-unit/verify.py` as in its checkpoint.
Preserve historical recordings, bindings, receipts and entry before-images.
No activation, known difference or historical receipt exception.

"""
    path.write_text(source.replace("# Handoff\n\n", "# Handoff\n\n" + current, 1), encoding="utf-8")
    path = ROOT / "rust/delivery-plan.md"
    source = path.read_text(encoding="utf-8").replace("Other F4 families remain open.",
        "F4e is complete under ADR-120: [ARM32/Thumb integer programs](arm32-integer-unit/CHECKPOINT.md).\nOther F4 families remain open.", 1)
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/semantics-plan.md"
    source = path.read_text(encoding="utf-8").replace("[latest checkpoint](aarch64-comparison-unit/CHECKPOINT.md)", "[latest checkpoint](arm32-integer-unit/CHECKPOINT.md)", 1)
    source = source.replace("F4d conditional comparison (ADR-119) is complete.", "F4d conditional comparison (ADR-119) and F4e ARM32/Thumb integer programs (ADR-120) are complete.", 1)
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/GLOSSARY.md"
    path.write_text(path.read_text(encoding="utf-8") + "\n## ARM32/Thumb integer programs (ADR-120)\n\nF4e groups scalar logical/tests, carry/reverse arithmetic, additional shifts/CLZ, multiply/long accumulate and division under existing live execution APIs. Native conditional flags, paired publication and taint quirks are implemented in the ARM32 execution modules.\n", encoding="utf-8")
    path = ROOT / "rust/arm32-integer-plan.md"
    path.write_text(path.read_text(encoding="utf-8").replace("Claim: `codex-f4e-2026-11-25`, authorized", "Claim: `codex-f4e-2026-11-25`, complete under ADR-120; authorized", 1), encoding="utf-8")
    spec = importlib.util.spec_from_file_location("f4e_final_audit", ROOT / "rust/arm32-integer-unit/verify.py")
    verifier = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(verifier)
    verifier.preserve()
    print(evidence)


if __name__ == "__main__":
    main()
