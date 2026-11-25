"""Publish one capability checkpoint from verified current milestone receipts."""

import hashlib
import importlib.util
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/aarch64-comparison-integration"


def main():
    """Require complete evidence, update current status and preserve historical boundaries."""
    receipt = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert receipt["passed"] and receipt["gate"]["passed"]
    assert all(v["passed"] for v in receipt["workspace"].values())
    assert all(v["passed"] for v in receipt["affected_gates"].values())
    assert len(receipt["shadows"]) == 4 and all(v["mismatches"] == 0 for v in receipt["shadows"].values())
    assert receipt["coverage"]["passed"] and receipt["native_contracts"]["passed"]
    assert receipt["coverage"]["new_native_handler_ids"] == [36, 37]
    for name, wanted in receipt["source_sha256"].items():
        assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted, name
    cases, retained, bench = receipt["cases"], receipt["retained"], receipt["bench"][0]
    evidence = f"""All {cases:,} new recorded cases match; gate passes {len(receipt['gate']['checks'])}/12.
Four shadow modes have zero mismatches. All {retained['adapters']} retained
adapters freshly match {retained['cases']:,} native/Rust cases; affected
F1/F2/F3/F4a/F4b/F4c/NOP gates pass. The measured map has
{receipt['map_adapters']} adapters/{cases + retained['cases']:,} cases with unchanged recording source pins.
Twelve new public capability tests and one transport test join
{receipt['workspace']['tests']['passed_tests']:,} passing workspace tests.
Workspace fmt, locked offline all-target check, warnings-denied Clippy and
debug/release builds pass. Isolated characterization fixtures average
{bench['original_ns']/1000:.3f} us native versus {bench['rust_ns']/1000:.3f} us Rust,
{bench['speedup']:.2f}x including setup, observations, JSON, traversal and bridge.
This measures the fixture, not application speed."""
    capability = """Existing binding-free owner/scoped Instruction/BasicBlock processing and
prepared-semantics APIs now execute scalar W/X CCMP and CCMN, register and
five-bit immediate forms. Public programs chain comparisons, select values,
follow conditional paths and store results with symbolic/tainted inputs.

Preserve the native temporary expression before condition reads, a single
incoming-condition snapshot, nested flag ITEs and C/N/V/Z then PC publication.
Flags inherit temporary source taint even when fallback constants are selected;
condition-only taint is ignored. Comparison creates no path or conditionTaken
change. Actual returned expression roots, callback mutation/reentry and partial
errors retain their completed effects. Existing malformed operand, safe borrow
and migration-domain errors remain explicit. No unsafe or production dependency
is added."""
    remaining = """F1-F3 and F4a-F4d are delivered. Remaining F4 families include ARM32
logical/other shifts and additional arithmetic, general bitfields, other memory
handlers and SIMD. Solver/LLVM, active lifecycle/suspended aliases and new
targets remain open. Whole-library migration is incomplete. Continue with one
coherent workload capability under ADR-112 and rust-anything."""
    checkpoint = f"""# F4d: AArch64 conditional comparison programs

Complete under ADR-119, 2026-11-25; claim `codex-f4d-2026-11-25` is done.

## Public capability

{capability}

Production: `arm-context-core/src/execution_comparison.rs` and shared dispatch
in `execution.rs`; [public tests](../arm-context-core/tests/aarch64_comparison.rs).
No new public API is required.

## Fresh evidence

{evidence}

[Validation](../aarch64-comparison-integration/validation.json) |
[Gate](../aarch64-comparison-integration/gate.json) |
[Retained corpora](../aarch64-comparison-integration/retained.json) |
[Affected gates](../aarch64-comparison-integration/affected-gates.json) |
[Coverage](../aarch64-comparison-integration/coverage.json) |
[Native contracts](../aarch64-comparison-integration/native-contracts.json) |
[Measured map](../aarch64-comparison-integration/PORT_MAP.md) |
[Preservation](../aarch64-comparison-integration/preservation.json).

## Oracle and finite coverage

All 218 input-only programs succeed in pinned native Triton
`0ff0315021c416995e169334b25eb84f818caaeb`. The corpus contains 20,928
structured requests and 211 generated invalid requests. Native observations
repeat exactly and were sealed before changing production dispatch.
Register/immediate W/X forms cover all encoded conditions, all incoming flag
combinations and all fallback nibbles, with edge immediates and zero sources.
Six complete workloads compose comparisons with memory, selection and branches.

Supplemental independent native checks validate 32,768 condition/fallback
combinations, 28 arithmetic edge cases, 32 taint combinations and the incoming
HI snapshot trap with exact source/flag reads and C/N/V/Z/PC writes. Public
Rust tests independently exercise Boolean/arithmetic models, snapshot ASTs,
taint, symbolic flags, callback edits, replaced temporary roots, partial write
failure, public workloads, scoped execution and malformed/borrow boundaries.

The full-state corpus compares ASTs, effects, concrete/symbolic/taint/path
state, callbacks, modes, replacement roots and reentry/failures. Prepared
block routes use the source-derived IrBuilder loop around actual native
handlers because Python exposes no corresponding overload. Native and Rust
share input bytecode and serializers, not computed expected results.
ADR-029 preserves equivalent-key effect membership without pointer ordering.
Arbitrary decorated prepared operands, graph/destructor lifetimes and every
possible input are outside this finite evidence.

Historical sources, observations, bindings and receipts retain entry bytes
or exact before-images. Regenerated historical caches are restored from saved
entry bytes; no historical source/receipt exception is needed. No known
difference, float tolerance, gate waiver or source activation is introduced.
[Primary-source contracts](../research/aarch64-comparison-contracts.md).

## Reproduce

```powershell
$f4dPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f4dPythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f4dPythonRoot/python.exe"
& "$f4dPythonRoot/python.exe" rust/aarch64-comparison-fixtures/native_contracts.py
& "$f4dPythonRoot/python.exe" rust/aarch64-comparison-fixtures/coverage.py
& "$f4dPythonRoot/python.exe" rust/aarch64-comparison-unit/verify.py
```

Individual phases accept `--phase`. Keep compilation and DLL-loaded checks
in separate processes. Locked offline workspace checks cover the unit-local
lockfile warning. Preserve historical verifier receipts.

## Remaining scope

{remaining}
"""
    (ROOT / "rust/aarch64-comparison-unit/CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/DECISIONS.md"
    source = path.read_text(encoding="utf-8")
    assert "## ADR-119:" not in source
    path.write_text(source + f"""\n## ADR-119: Deliver AArch64 conditional comparison programs

Status: accepted and implemented (2026-11-25).

Context: The user continued rust-anything after F4c. ADR-112 groups related
handlers and their callers into one usable capability in the accepted ARM scope.

Decision: {capability}

{evidence}

[Checkpoint](aarch64-comparison-unit/CHECKPOINT.md) |
[Validation](aarch64-comparison-integration/validation.json).
The checkpoint states exact oracle, finite coverage and preservation boundaries.
No behavior difference, tolerance, waiver or source activation is introduced.

Consequences: {remaining}
""", encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    source = path.read_text(encoding="utf-8")
    source = source.replace("| F4d: AArch64 conditional comparisons | Claimed by `codex-f4d-2026-11-25` | [Acceptance, dependencies and test impact](aarch64-comparison-plan.md). |",
        "| F4d: AArch64 conditional comparisons | Done, ADR-119; `codex-f4d-2026-11-25` | [Public workloads and validation](aarch64-comparison-unit/CHECKPOINT.md). |", 1)
    source = source.replace("Open after F4c", "Open after F4d", 1)
    source = source.replace("ADR-118 is the latest completed implementation checkpoint.",
        f"ADR-119 is the latest completed implementation checkpoint.\n\n{evidence}\n\n[Current checkpoint](aarch64-comparison-unit/CHECKPOINT.md).\n\n{remaining}\n\nThe following ADR-118 results are historical.", 1)
    source = source.replace("[Current checkpoint](aarch64-select-unit/CHECKPOINT.md)", "[Previous checkpoint](aarch64-select-unit/CHECKPOINT.md)", 1)
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    source = path.read_text(encoding="utf-8").replace("## Active handoff: F4c", "## Previous handoff: F4c", 1)
    current = f"""## Active handoff: F4d complete (ADR-119, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
F4d is complete under `codex-f4d-2026-11-25`.
[Checkpoint](aarch64-comparison-unit/CHECKPOINT.md) |
[Validation](aarch64-comparison-integration/validation.json).

{evidence}

{remaining}

Reproduce with `aarch64-comparison-unit/verify.py` as in its checkpoint.
Preserve historical recordings, bindings, receipts and entry before-images.
No activation, known difference or historical receipt exception.

"""
    path.write_text(source.replace("# Handoff\n\n", "# Handoff\n\n" + current, 1), encoding="utf-8")
    path = ROOT / "rust/delivery-plan.md"
    source = path.read_text(encoding="utf-8")
    marker = "Other F4 families remain open."
    source = source.replace(marker, "F4d is complete under ADR-119: [AArch64 conditional comparison programs](aarch64-comparison-unit/CHECKPOINT.md).\n" + marker, 1)
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/semantics-plan.md"
    source = path.read_text(encoding="utf-8").replace("[latest checkpoint](aarch64-select-unit/CHECKPOINT.md)", "[latest checkpoint](aarch64-comparison-unit/CHECKPOINT.md)", 1)
    source = source.replace("F4c conditional selection (ADR-118) are complete.", "F4c conditional selection (ADR-118) are complete. F4d conditional comparison (ADR-119) is complete.", 1)
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/GLOSSARY.md"
    source = path.read_text(encoding="utf-8")
    path.write_text(source + "\n## AArch64 conditional comparison (ADR-119)\n\nF4d groups CCMP/CCMN register and immediate forms. A volatile temporary precedes the incoming-condition snapshot; four flag ITEs choose computed flags or NZCV fallback bits. Source-only temporary taint and C/N/V/Z publication live in `execution_comparison.rs`.\n", encoding="utf-8")
    path = ROOT / "rust/aarch64-comparison-plan.md"
    source = path.read_text(encoding="utf-8").replace("Claim: `codex-f4d-2026-11-25`, following", "Claim: `codex-f4d-2026-11-25`, complete under ADR-119 following", 1)
    path.write_text(source, encoding="utf-8")
    spec = importlib.util.spec_from_file_location("f4d_final_audit", ROOT / "rust/aarch64-comparison-unit/verify.py")
    verifier = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(verifier)
    verifier.preserve()
    print(evidence)


if __name__ == "__main__":
    main()
