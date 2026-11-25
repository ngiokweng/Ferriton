"""Publish one complete field parsing and packing capability from fresh evidence."""

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/arm-field-integration"


def main():
    """Check all milestone receipts before marking the single claim complete."""
    receipt = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert receipt["passed"] and receipt["gate"]["passed"]
    assert all(v["passed"] for v in receipt["workspace"].values())
    assert all(v["passed"] for v in receipt["affected_gates"].values())
    assert len(receipt["shadows"]) == 4 and all(v["mismatches"] == 0 for v in receipt["shadows"].values())
    assert receipt["coverage"]["passed"] and receipt["native_contracts"]["passed"]
    for name, wanted in receipt["source_sha256"].items():
        assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted, name
    cases, retained, bench = receipt["cases"], receipt["retained"], receipt["bench"][0]
    evidence = f"""All {cases:,} new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All {retained['adapters']} retained
adapters freshly match {retained['cases']:,} native/Rust cases; all nine affected
execution/NOP gates pass. The measured map has {receipt['map_adapters']} adapters and
{cases + retained['cases']:,} cases with unchanged recording source pins.
Nineteen public field workload/model tests and one transport test join
{receipt['workspace']['tests']['passed_tests']:,} passing workspace tests. Workspace fmt,
locked offline all-target check, warnings-denied Clippy and debug/release builds pass.
Independent concrete native models pass {receipt['native_contracts']['independent_native_cases']:,} checks.
Characterization fixture timing is {bench['original_ns']/1000:.3f} us native versus
{bench['rust_ns']/1000:.3f} us Rust, {bench['speedup']:.2f}x including setup, observations,
JSON, traversal and bridge. This measures the fixture, not application speed."""
    capability = """Existing binding-free owner/scoped Instruction/BasicBlock processing and
prepared-semantics APIs now execute 31 additional native scalar handlers:
AArch64 BFI/BFXIL/SBFIZ/SBFX/UBFIZ/UBFX, SXTB/SXTH/SXTW/UXTB/UXTH;
ARM32 BFC/BFI/SBFX/UBFX, SXTB/SXTH/SXTB16/SXTAB/SXTAH/SXTAB16 and unsigned
counterparts, RBIT/REV/REV16/REVSH. ARM and Thumb recorded forms parse,
repack and store fields; public Rust workloads also load symbolic/tainted inputs.

Preserve native extract/concat/extension ASTs, metadata-only field immediates,
read/publication/PC ordering and callback replacement/partial failures.
AArch64 insertion unions destination taint; ARM32 BFI ignores retained destination
taint and BFC uses immediate taint. Paired adds wrap independently per halfword.
RBIT/REV16 snapshot the second condition before publication, and REV keeps its
special pipelined-PC and execution-mode behavior. Existing malformed-operand,
safe-borrow and migration-domain diagnostics remain explicit. No unsafe or
production dependency is added; no new public entry point is required."""
    remaining = """F1-F3 and F4a-F4f are delivered. Remaining memory handlers, further scalar/DSP
families and SIMD remain open, along with solver/LLVM, active lifecycle aliases
and new release targets. Whole-library migration is incomplete. Continue with
one coherent workload capability under ADR-112 and rust-anything."""
    checkpoint = f"""# F4f: ARM field parsing and packing programs

Complete under ADR-121, 2026-11-25; claim `codex-f4f-2026-11-25` is done.

## Public capability

{capability}

Production: `arm-context-core/src/execution_fields.rs`,
`execution_arm32_fields.rs` and both architecture dispatch/validation paths.
[AArch64 public tests](../arm-context-core/tests/aarch64_fields.rs) |
[ARM32 public tests](../arm-context-core/tests/arm32_fields.rs).
The previous unported-instruction regression now uses YIELD because UXTB
has become supported; its entry version is preserved in an exact before-image.

## Fresh evidence

{evidence}

[Validation](../arm-field-integration/validation.json) |
[Gate](../arm-field-integration/gate.json) |
[Retained corpora](../arm-field-integration/retained.json) |
[Affected gates](../arm-field-integration/affected-gates.json) |
[Coverage](../arm-field-integration/coverage.json) |
[Native contracts](../arm-field-integration/native-contracts.json) |
[Measured map](../arm-field-integration/PORT_MAP.md) |
[Preservation](../arm-field-integration/preservation.json).

## Oracle and finite evidence

All 193 input-only programs succeed against pinned native Triton
`0ff0315021c416995e169334b25eb84f818caaeb`; observations repeat exactly and
were sealed before dispatch wiring. There are 14,668 structured requests and
211 generated invalid requests. Six owner/scoped/instruction/block routes,
eight mode combinations and nine callback configurations exercise source overlap,
bit/sign boundaries, rotated ARM/Thumb extension sources, conditional ARM and
Thumb IT consumers, replacement roots, reentry and partial failures.

The full-state corpus compares instruction ASTs/effects, concrete/symbolic/taint/
path state, memory, modes and callback order. Prepared block routes compose the
actual native per-instruction API because its Python wrapper has no matching block
overload. ADR-029 retains equivalent-key effect membership without pointer ordering.
Independent concrete models use Python masks/sign arithmetic/lane wrapping,
not expected values from Rust or the original AST implementation.

Thumb simple extension/bitfield/permutation forms are recorded. Thumb DSP paired
and add-extension encodings are not in this corpus; their shared native handlers
are proved with ARM forms. Arbitrary prepared graph/operand edits, width-zero and
u32-wrapped bitfield metadata, PC edge forms and graph/destructor lifetimes remain
outside this finite equivalence claim. Prepared invalid-range errors have public
Rust regression tests checked against the primary source.

Historical sources, recordings, bindings and receipts retain entry bytes or exact
before-images. Reproducible Cargo build caches are excluded from preservation;
new build caches live under root `target/`. No behavior difference, tolerance,
gate waiver or source activation occurs. Primary sources:
[AArch64 contracts](../research/arm-field-aarch64-contracts.md) |
[ARM32 contracts](../research/arm-field-arm32-contracts.md).

## Reproduce

```powershell
$f4fPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f4fPythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f4fPythonRoot/python.exe"
& "$f4fPythonRoot/python.exe" rust/arm-field-fixtures/native_contracts.py
& "$f4fPythonRoot/python.exe" rust/arm-field-fixtures/coverage.py
& "$f4fPythonRoot/python.exe" rust/arm-field-unit/verify.py
```

Verifier phases accept `--phase`. Use separate processes for DLL-loaded checks
and compilation. Preserve historical receipts. New fixture regeneration alone
uses Keystone under `target/f4f-tools`; recorded bytecodes need no assembler.

## Remaining scope

{remaining}
"""
    (ROOT / "rust/arm-field-unit/CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    source = path.read_text(encoding="utf-8")
    source = source.replace("| F4f: ARM field parsing and packing programs | Claimed by `codex-f4f-2026-11-25` | [Acceptance, dependencies and impact](arm-field-plan.md). |",
        "| F4f: ARM field parsing and packing programs | Done, ADR-121; `codex-f4f-2026-11-25` | [Public workloads and validation](arm-field-unit/CHECKPOINT.md). |")
    source = source.replace("| Open after F4e |", "| Open after F4f |", 1)
    marker = "ADR-120 is the latest completed implementation checkpoint."
    source = source.replace(marker, "ADR-121 is the latest completed implementation checkpoint.\n\n" + evidence +
        "\n\n[Current checkpoint](arm-field-unit/CHECKPOINT.md).\n\n" + remaining + "\n\nThe following ADR-120 results are historical.", 1)
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    source = path.read_text(encoding="utf-8").replace("## Active handoff: F4e", "## Previous handoff: F4e", 1)
    active = f"""## Active handoff: F4f complete (ADR-121, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
F4f is complete under `codex-f4f-2026-11-25`.
[Checkpoint](arm-field-unit/CHECKPOINT.md) | [Validation](arm-field-integration/validation.json).

{evidence}

{remaining}

Reproduce with `arm-field-unit/verify.py` as in its checkpoint. Preserve historical
sources, recordings, bindings and receipts; reproducible Cargo caches are excluded.
No activation, known difference or tolerance. Current semantic and finite-form
limits are in the checkpoint; no capability is currently claimed.

"""
    path.write_text(source.replace("# Handoff\n\n", "# Handoff\n\n" + active, 1), encoding="utf-8")
    path = ROOT / "rust/DECISIONS.md"
    source = path.read_text(encoding="utf-8")
    if "## ADR-121:" not in source:
        source += f"""\n## ADR-121: Deliver ARM field parsing and packing programs

Status: accepted and implemented (2026-11-25).

Context: The user continued rust-anything and requested larger migration units.
This single capability groups 31 related AArch64/ARM32 handlers, shared engines
and public parsing/packing workloads. Internal handlers are not separate deliveries.

Decision: {capability}

{evidence}

[Checkpoint](arm-field-unit/CHECKPOINT.md) states exact oracle, finite decoded-form
and preservation boundaries. Historical compiled Cargo caches are reproducible
outputs, excluded from entry-byte preservation; sources/recordings/receipts retain
exact bytes or before-images. Existing UXTB rejection regression uses YIELD now.

Consequences: {remaining}
"""
        path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/delivery-plan.md"
    source = path.read_text(encoding="utf-8")
    source = source.replace("Other F4 families remain open.", "F4f is complete under ADR-121: [ARM field parsing and packing programs](arm-field-unit/CHECKPOINT.md).\nOther F4 families remain open.", 1)
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/semantics-plan.md"
    source = path.read_text(encoding="utf-8")
    source = source.replace("(arm32-integer-unit/CHECKPOINT.md)", "(arm-field-unit/CHECKPOINT.md)", 1)
    source = source.replace("Planning checkpoint:", "F4f field parsing/packing (ADR-121) is complete across both ARM architectures.\n\nPlanning checkpoint:", 1)
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/GLOSSARY.md"
    source = path.read_text(encoding="utf-8")
    source += "\n## Field parsing and packing (F4f, ADR-121)\n\nNative scalar bitfields keep their extract/concat/extension ASTs through `execution_fields`\nand `execution_arm32_fields`; public callers retain the existing processing and prepared\nsemantics APIs. Paired extend/add means two independent halfword operations in one\nARM32 scalar register, with no cross-lane carry. Taint follows native handlers rather\nthan projecting expression dependencies onto retained bits.\n"
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/arm-field-plan.md"
    source = path.read_text(encoding="utf-8").replace("Claimed by `codex-f4f-2026-11-25`", "Complete under ADR-121; claim `codex-f4f-2026-11-25` is done")
    path.write_text(source, encoding="utf-8")
    print(evidence)


if __name__ == "__main__":
    main()
