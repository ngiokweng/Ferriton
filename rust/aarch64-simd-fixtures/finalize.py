"""Deliver F4i only after all final integration receipts and source pins pass."""

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/aarch64-simd-integration"


def main():
    """Write the completed capability, evidence and bounded next-step handoff."""
    result = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert result["passed"] and result["gate"]["passed"]
    assert all(check["passed"] for check in result["workspace"].values())
    assert all(gate["passed"] for gate in result["affected_gates"].values())
    assert len(result["shadows"]) == 4 and all(mode["mismatches"] == 0 for mode in result["shadows"].values())
    assert result["final_retained_rust"]["passed"]
    for name, expected in result["source_sha256"].items():
        assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == expected, name
    bench, retained, final = result["bench"][0], result["retained"], result["final_retained_rust"]
    checks = len(result["gate"]["checks"])
    evidence = f"""All {result['cases']:,} new recorded cases match; gate passes {checks}/{checks}.
Four shadow modes have zero mismatches. All {retained['adapters']} retained native
corpora freshly match {retained['cases']:,} cases; the final rebuilt Rust replay matches
all {final['cases']:,} cases across {final['adapters']} adapters, bound to final source and DLL hashes.
All {len(result['affected_gates'])} affected execution/NOP gates pass. The measured map has
{result['map_adapters']} adapters and {final['cases']:,} cases with unchanged source pins.
Sixteen public SIMD tests and one transport test join {result['workspace']['tests']['passed_tests']:,} passing
workspace tests. Fmt, locked offline all-target check, warnings-denied Clippy and
debug/release builds pass. Independent native models pass
{result['native_contracts']['concrete_checks']:,} byte/integer/IEEE checks.
Characterization fixtures average {bench['original_ns']/1000:.3f} us native versus
{bench['rust_ns']/1000:.3f} us Rust, {bench['speedup']:.2f}x including setup, observations,
JSON, traversal and bridge. This measures the fixtures, not application speed."""
    capability = """Existing binding-free owner/scoped instruction and BasicBlock processing and
prepared-semantics APIs now execute the eight remaining dedicated native SIMD
handlers: FMOV, LD3/LD3R/LD4/LD4R, MOVI, UMOV and XTN. Shared MOV, ADD/SUB,
MUL/SMULL/UMULL/NEG, logical and bit-transform handlers accept the recorded
vector forms and scalar D forms. Public workloads deinterleave data, transform
and store a symbolic vector, replicate/narrow packed data and extract scalars.

Native packed arithmetic, fixed-32-bit multiply extension, source lane width
errors, AND/EOR/ORR short-arrangement truncation, dropped MSL decoration,
unlinked UMOV reads, nested XTN concat shape, repeated replicate reads,
expression-only structure-load taint and live post-index base reads are preserved.
No production crate, dependency, unsafe code or public entry point is added."""
    remaining = """F1-F3 and F4a-F4i are delivered. Static source inventory finds Rust routes for
all 175 instruction IDs in the pinned native AArch64 dispatch. This is handler
routing coverage, not all-encoding or arbitrary prepared-operand conformance.
The recorded forms and explicit native errors remain the supported boundary.
Native-unsupported SIMD families (including LD1/LD2, DUP, XTN2 and floating
arithmetic), PAC/AUT aliases, PSTATE and LDAXP/STLXP remain source/decoder limits.
Remaining ARM32/Thumb families can be inventoried for the next capability;
solver/LLVM, lifecycle aliases and new release targets retain existing decisions.
Whole-library migration is incomplete. No capability is currently claimed."""
    limits = """The corpus covers 201 immutable input programs, 11,280 structured requests and
211 generated invalid requests; six public routes, eight mode combinations and
fifteen hook configurations. Three complete caller programs finish across all
six routes. 180 programs have successful native executions; 21 intentionally
reach native errors. Static dispatch coverage is separate from this finite
behavioral evidence and does not claim a hardware NEON implementation.

The original 9,883 cases remain an exact byte prefix. A first native-only
supplement adds 768 actual parent-Q-register publication failure/live-base cases;
a second adds 840 widening/scalar-D/multiply-lane cases before widening routes
are wired. Every earlier program and expected observation retains its bytes or
an exact frozen copy. Sources, recordings, bindings and receipts retain entry
bytes or before-images; reproducible Cargo caches are excluded. No tolerance,
known difference, source activation or historical gate waiver is introduced."""
    checkpoint = f"""# F4i: AArch64 native SIMD programs complete

Complete under ADR-124 and `codex-f4i-2026-11-25`.

{capability}

{evidence}

[Validation](../aarch64-simd-integration/validation.json) |
[Gate](../aarch64-simd-integration/gate.json) |
[Coverage](../aarch64-simd-integration/coverage.json) |
[Native models](../aarch64-simd-integration/native-contracts.json) |
[Native dispatch inventory](../aarch64-simd-integration/dispatch-inventory.json) |
[Retained native/Rust replays](../aarch64-simd-integration/retained.json) |
[Final Rust replay](../aarch64-simd-integration/final-rust-replay.json) |
[Affected gates](../aarch64-simd-integration/affected-gates.json) |
[Preservation](../aarch64-simd-integration/preservation.json) |
[Measured map](../aarch64-simd-integration/PORT_MAP.md) |
[Source contracts](../research/aarch64-simd-contracts.md) |
[Public Rust tests](../arm-context-core/tests/aarch64_simd.rs).

{limits}

Reproduce with the retained isolated Python/runtime:

```powershell
$simdPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$simdPythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$simdPythonRoot/python.exe"
& $env:PYO3_PYTHON rust/aarch64-simd-fixtures/native_contracts.py
& $env:PYO3_PYTHON rust/aarch64-simd-fixtures/coverage.py
& $env:PYO3_PYTHON rust/aarch64-simd-fixtures/dispatch_inventory.py
& $env:PYO3_PYTHON rust/aarch64-simd-unit/verify.py
```

The verifier supports isolated `--phase` execution; frozen programs replay
without Keystone. Preserve historical evidence and stop before the next unit.

{remaining}
"""
    (ROOT / "rust/aarch64-simd-unit/CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    source = path.read_text(encoding="utf-8").removeprefix("# Handoff\n\n").replace("## Active handoff:", "## Previous handoff:", 1)
    path.write_text("# Handoff\n\n## Active handoff: F4i complete (ADR-124, 2026-11-25)\n\n"
        "Load rust-anything and [delivery-plan.md](delivery-plan.md).\n"
        "[Checkpoint](aarch64-simd-unit/CHECKPOINT.md) | [Validation](aarch64-simd-integration/validation.json).\n\n"
        + evidence + "\n\n" + remaining + "\n\nReproduce with `aarch64-simd-unit/verify.py`; preserve historical evidence.\n\n" + source, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    source = path.read_text(encoding="utf-8").replace("Claimed by `codex-f4i-2026-11-25`", "Done, ADR-124; `codex-f4i-2026-11-25`", 1)
    source = source.replace("| F4 remaining ARM execution coverage | AArch64 SIMD next | Vector and structure-load capability before further ARM32. |",
        "| F4 remaining ARM execution coverage | Native AArch64 SIMD delivered | Inventory remaining ARM32/Thumb workloads; preserve finite native-form limits. |", 1)
    source = source.replace("ADR-123 is the latest completed implementation checkpoint.", "ADR-124 is the latest completed implementation checkpoint.\n\n" + evidence
        + "\n\n[Current checkpoint](aarch64-simd-unit/CHECKPOINT.md).\n\n" + remaining + "\n\nThe following ADR-123 results are historical.", 1)
    path.write_text(source, encoding="utf-8")
    with (ROOT / "rust/DECISIONS.md").open("a", encoding="utf-8") as stream:
        stream.write("\n## ADR-124: Deliver native AArch64 SIMD programs\n\nStatus: accepted and implemented (2026-11-25).\n\n"
            "Context: The user authorized the next rust-anything unit after F4h; ADR-112 and ADR-122 retain capability-sized, AArch64-first scope.\n\nDecision: "
            + capability + "\n\n" + evidence + "\n\n" + limits + "\n\nConsequences: " + remaining + "\n")
    path = ROOT / "rust/delivery-plan.md"
    source = path.read_text(encoding="utf-8").replace("Other F4 families remain open.",
        "F4i is complete under ADR-124: [Native AArch64 SIMD programs](aarch64-simd-unit/CHECKPOINT.md).\nOther F4 families remain open.", 1)
    source = source.replace("Current priority (2026-11-25): complete the AArch64 architecture before\nfurther ARM32/Thumb porting. Keep capability-sized units. AArch64 W-register\nforms remain part of the 64-bit architecture. F4g groups scalar memory families,\npairs and exclusive programs; remaining AArch64 SIMD group\nfollow before resuming 32-bit coverage.",
        "Current state (2026-11-25): F4i delivers the remaining native AArch64 SIMD\nhandlers and recorded shared vector forms. All 175 native-dispatched AArch64\nIDs have Rust routes, with finite decoded-form coverage and explicit source\nlimits. Keep capability-sized units when inventorying remaining ARM32/Thumb work.")
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/semantics-plan.md"
    source = path.read_text(encoding="utf-8").replace("[latest checkpoint](aarch64-system-unit/CHECKPOINT.md)", "[latest checkpoint](aarch64-simd-unit/CHECKPOINT.md)", 1)
    source = source.replace("AArch64 SIMD is next before further ARM32/Thumb coverage.", "F4i native AArch64 SIMD (ADR-124) is complete. All 175 native dispatch IDs\nhave Rust routes; the checkpoint states finite form/source limits. Remaining\nARM32/Thumb capabilities are subject to the next inventory.", 1)
    path.write_text(source, encoding="utf-8")
    with (ROOT / "rust/GLOSSARY.md").open("a", encoding="utf-8") as stream:
        stream.write("\n- **Native SIMD capability**: F4i's eight dedicated AArch64 handlers and shared vector forms, preserving the pinned library's packed rather than hardware per-lane behavior.\n"
            "- **Structure-load expression taint**: native LD3/LD4/replicate handlers mark the resulting expressions without changing register-taint engine state.\n"
            "- **Dispatch-ID coverage**: static routing evidence for the native handler table; distinct from decoded-form behavioral conformance.\n")
    path = ROOT / "rust/aarch64-simd-plan.md"
    source = path.read_text(encoding="utf-8").replace("Claim: `codex-f4i-2026-11-25`.", "Complete under ADR-124; claim `codex-f4i-2026-11-25` is done.", 1)
    path.write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
