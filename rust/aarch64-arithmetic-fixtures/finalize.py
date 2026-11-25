"""Publish the F4b delivery only from successful current milestone receipts."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/aarch64-arithmetic-integration"


def edit(name, old, new):
    """Replace a current status once while retaining historical checkpoint text."""
    path = ROOT / "rust" / name
    source = path.read_text(encoding="utf-8")
    assert old in source, (name, old)
    path.write_text(source.replace(old, new, 1), encoding="utf-8")


def main():
    """Write a concise checkpoint, ADR and next-session pointers from measured evidence."""
    receipt = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    coverage = json.loads((AUDIT / "coverage.json").read_text(encoding="utf-8"))
    assert receipt["passed"] and receipt["gate"]["passed"] and coverage["passed"]
    assert all(value["passed"] for value in receipt["workspace"].values())
    assert all(value["passed"] for value in receipt["affected_gates"].values())
    assert all(value["mismatches"] == 0 for value in receipt["shadows"].values())
    assert len(coverage["new_native_handler_ids"]) == 20
    assert receipt["final_retained_rust"]["passed"]
    assert receipt["final_retained_rust"]["cases"] == receipt["retained"]["cases"]
    cases, retained = receipt["cases"], receipt["retained"]
    bench = receipt["bench"][0]
    evidence = f"""All {cases:,} new cases match; gate passes {len(receipt['gate']['checks'])}/12.
All four shadow modes have zero mismatches. All {retained['adapters']} retained
adapters freshly match {retained['cases']:,} native/Rust cases; affected
F1/F2/F3/F4a/NOP gates pass. The measured map has {receipt['map_adapters']}
adapters/{cases + retained['cases']:,} cases with unchanged recording source pins.
Thirteen public capability tests and one transport test join
{receipt['workspace']['tests']['passed_tests']:,} passing workspace tests.
Fmt, locked offline all-target check, warnings-denied Clippy and debug/release
builds pass. Isolated fixtures average {bench['original_ns']/1000:.3f} us native
versus {bench['rust_ns']/1000:.3f} us Rust, {bench['speedup']:.2f}x including setup,
observations, JSON, traversal and bridge. This measures the characterization
fixture, not application speed."""
    capability = """The binding-free owner/scoped Instruction/BasicBlock processing and prepared
semantics APIs now execute scalar W/X ADC/ADCS, SBC/SBCS, NGC/NGCS,
MUL/MNEG, MADD/MSUB, SDIV/UDIV; SMADDL/SMSUBL/SMULL/SMNEGL and
UMADDL/UMSUBL/UMULL/UMNEGL; SMULH/UMULH. Public programs load,
multiply/accumulate/divide and store symbolic/tainted values, propagate
carries/borrows and branch on arithmetic flags. No new public API is required.

Carry inputs retain their register-read effects. Flags use the actual returned
destination expression and native C/N/V/Z order; SBC retains source-1 range
metadata. Division preserves the zero-divisor ITE and wrapping signed overflow.
Long/high multiplication retains signed/unsigned extension and accumulator-left
AST shapes. All source operands are read before constructing the operation;
taint is queried after publication callbacks. Partial errors preserve completed
state. Existing malformed operand, safe borrow and migration-domain errors
remain explicit. No unsafe or production dependency is added."""
    remaining = """F1-F3, F4a and F4b are delivered. Remaining F4 families include ARM32
logical/other shifts and additional arithmetic, general bitfields, conditional
selects, other memory handlers and SIMD. Solver/LLVM, active lifecycle/suspended
aliases and new targets remain open. Whole-library migration is incomplete.
Continue with one coherent workload capability under ADR-112 and rust-anything."""
    checkpoint = f"""# F4b: AArch64 arithmetic programs

Complete under ADR-117, 2026-11-25; claim `codex-f4b-2026-11-25` is done.

## Public capability

{capability}

Production: `arm-context-core/src/execution_arithmetic.rs` and shared dispatch
in `execution.rs`; [public tests](../arm-context-core/tests/aarch64_arithmetic.rs).
The retained migration-gap test now uses still-unported CSEL instead of MUL;
its previous source and unchanged assertion are preserved in the before-image.

## Fresh evidence

{evidence}

[Validation](../aarch64-arithmetic-integration/validation.json) |
[Gate](../aarch64-arithmetic-integration/gate.json) |
[Retained corpora](../aarch64-arithmetic-integration/retained.json) |
[Affected gates](../aarch64-arithmetic-integration/affected-gates.json) |
[Coverage](../aarch64-arithmetic-integration/coverage.json) |
[Measured map](../aarch64-arithmetic-integration/PORT_MAP.md) |
[Preservation](../aarch64-arithmetic-integration/preservation.json).

## Oracle and finite coverage

The 124 input-only programs include 120 valid scalar programs and four retained
invalid carry encodings. There are 14,880 structured requests and 211 generated
invalid requests. Every final native observation repeated exactly before
production edits. The first preflight is archived byte-for-byte before adding
four correctly encoded carry chains. No expected output was hand-edited.
Ground truth is solver-free pinned Triton `0ff0315021c416995e169334b25eb84f818caaeb`.
Prepared block routes use the source-derived IrBuilder loop over real native
handlers because Python exposes no corresponding overload. Native and Rust
share bytecode inputs and observation serialization, not computed results.
ADR-029 preserves all equivalent-key effect members without pointer order.

Recordings cover complete ASTs/effects, flags, concrete/symbolic/taint/path
state, callbacks, nested execution, replacement roots and partial failures.
Public tests add independent widened-integer arithmetic, carry-only symbolic
inputs, failure at a flag publication and malformed/borrow boundaries.
Arbitrary callback metadata/graph edits, graph/destructor lifetimes and all
possible inputs are not established. The catching transport's error scan is
complemented by direct public error tests and recorded partial states.

Historical sources, observations, bindings and receipts retain entry bytes or
exact before-images. The preservation receipt explicitly records one changed
generated rlib in the old F4a Cargo cache; no source or observation is exempted.
No tolerance, known difference, gate waiver or source activation is introduced.
Research: [multiply contracts](../research/aarch64-arithmetic-multiply-contracts.md)
and [carry/division](../research/aarch64-arithmetic-carry-divide-contracts.md).

## Reproduce

```powershell
$f4bPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f4bPythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f4bPythonRoot/python.exe"
& "$f4bPythonRoot/python.exe" rust/aarch64-arithmetic-unit/verify.py
```

Use `--phase` for individual phases. Keep compilation and DLL-loaded checks
in separate processes. Root locked offline checks cover the gate's warning
about no unit-local lockfile. Preserve historical verifier receipts.

## Remaining scope

{remaining}
"""
    (ROOT / "rust/aarch64-arithmetic-unit/CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/DECISIONS.md"
    source = path.read_text(encoding="utf-8")
    assert "## ADR-117:" not in source
    source += f"""\n## ADR-117: Deliver AArch64 arithmetic programs

Status: accepted and implemented (2026-11-25).

Context: The user continued rust-anything after F4a. ADR-112 groups related
native handlers and their callers into one usable capability; F4b is the
arithmetic family within the already accepted ARM execution scope.

Decision: {capability}

{evidence}

[Checkpoint](aarch64-arithmetic-unit/CHECKPOINT.md) |
[Validation](aarch64-arithmetic-integration/validation.json).
The checkpoint states exact oracle, finite coverage and preservation boundaries.
No behavior difference, tolerance, gate waiver or source activation is introduced.

Consequences: {remaining}
"""
    path.write_text(source, encoding="utf-8")
    edit("MAP.md", "| F4b: AArch64 arithmetic programs | Claimed by `codex-f4b-2026-11-25` | [Acceptance scenarios, forms, impact and milestone](aarch64-arithmetic-plan.md). |",
        "| F4b: AArch64 arithmetic programs | Done, ADR-117; `codex-f4b-2026-11-25` | [Public workloads and validation](aarch64-arithmetic-unit/CHECKPOINT.md). |")
    edit("MAP.md", "ADR-116 is the latest completed implementation checkpoint.",
        "ADR-117 is the latest completed implementation checkpoint.\n\n" + evidence +
        "\n\n[Current checkpoint](aarch64-arithmetic-unit/CHECKPOINT.md).\n\n" + remaining +
        "\n\nThe following ADR-116 results are historical.")
    # The old link is now part of the explicitly labelled historical ADR-116 block.
    edit("HANDOFF.md", "## Active handoff: F4a complete", "## Previous handoff: F4a complete")
    edit("HANDOFF.md", "# Handoff\n", f"""# Handoff

## Active handoff: F4b complete (ADR-117, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
F4b AArch64 arithmetic programs is complete under `codex-f4b-2026-11-25`.
[Checkpoint](aarch64-arithmetic-unit/CHECKPOINT.md) |
[Validation](aarch64-arithmetic-integration/validation.json) |
[Measured map](aarch64-arithmetic-integration/PORT_MAP.md).

{evidence}

{remaining}

Reproduce with `aarch64-arithmetic-unit/verify.py` as in its checkpoint.
Preserve historical recordings, bindings, receipts and entry before-images.
The preservation receipt identifies one changed generated F4a Cargo cache rlib;
no historical source/observation is exempted. No activation or known difference.
""")
    edit("delivery-plan.md", "Other F4 families remain open. Use MAP for the current claim and implementation state.",
        "F4b is complete under ADR-117: [AArch64 arithmetic programs](aarch64-arithmetic-unit/CHECKPOINT.md).\nOther F4 families remain open. Use MAP for the current claim and implementation state.")
    edit("semantics-plan.md", "[latest checkpoint](aarch64-bitops-unit/CHECKPOINT.md).",
        "[latest checkpoint](aarch64-arithmetic-unit/CHECKPOINT.md). F4b arithmetic programs completed under ADR-117.")
    edit("aarch64-arithmetic-plan.md", "Claim: `codex-f4b-2026-11-25`, in progress", "Claim: `codex-f4b-2026-11-25`, complete under ADR-117")
    glossary = ROOT / "rust/GLOSSARY.md"
    with glossary.open("a", encoding="utf-8") as stream:
        stream.write("\n## AArch64 arithmetic programs (ADR-117)\n\n"
                     "F4b groups carry arithmetic, scalar multiply/accumulate/long/high products "
                     "and signed/unsigned division through the shared execution APIs. "
                     "Native carry reads are instruction effects; division retains its zero-divisor ITE. "
                     "Long extensions add 32 bits, high products add 64 and extract 127:64.\n")
    print(evidence)


if __name__ == "__main__":
    main()
