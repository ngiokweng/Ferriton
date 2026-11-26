"""Deliver one complete system/control capability after all milestone receipts pass."""

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/aarch64-system-integration"


def main():
    """Bind the handoff and accepted capability boundary to verified implementation bytes."""
    result = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert result["passed"] and result["gate"]["passed"]
    assert all(check["passed"] for check in result["workspace"].values())
    assert all(gate["passed"] for gate in result["affected_gates"].values())
    assert len(result["shadows"]) == 4 and all(mode["mismatches"] == 0 for mode in result["shadows"].values())
    for name, expected in result["source_sha256"].items():
        assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == expected, name
    bench, retained = result["bench"][0], result["retained"]
    evidence = f"""All {result['cases']:,} new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All {retained['adapters']} retained adapters
freshly match {retained['cases']:,} native/Rust cases; all {len(result['affected_gates'])} affected execution/NOP
gates pass. The measured map has {result['map_adapters']} adapters and
{result['cases'] + retained['cases']:,} cases with unchanged recording source pins.
Fourteen public system/control tests and one transport test join
{result['workspace']['tests']['passed_tests']:,} passing workspace tests. Workspace fmt, locked offline
all-target check, warnings-denied Clippy and debug/release builds pass.
Independent native word/integer/byte models pass {result['native_contracts']['independent_native_cases']:,} checks.
Characterization fixture timing is {bench['original_ns']/1000:.3f} us native versus
{bench['rust_ns']/1000:.3f} us Rust, {bench['speedup']:.2f}x including setup, observations,
JSON, traversal and bridge. This measures the fixture, not application speed."""
    capability = """Existing binding-free owner/scoped instruction and block processing and prepared
semantics now execute all 21 native address/system/authentication handlers:
ADR/ADRP, MRS/MSR, DMB/DSB/ISB, BRK/SVC, PACIA/PACIB/PACIZA/PACIZB and eight
authenticated branch/call forms. Public programs access position-independent
data, transfer symbolic/tainted system registers, cross barriers, stop at a
breakpoint and run authenticated calls through RET to SVC.

The port preserves native resolved-address ASTs with live PC taint, independent
64-bit NZCV, PAC pointer passthrough and ignored branch modifiers. BRK publishes
PC before returning Breakpoint; SVC returns NoFault. The owner fault latch is
reset after pre-IR and can be replaced by callback reentry. Existing BR/BLR
publication, taint and path ordering is reused. No production crate, dependency
or unsafe code is added; ARM32 execution handlers are unchanged."""
    remaining = """F1-F3 and F4a-F4h are delivered. AArch64 remains the priority before further
ARM32/Thumb work. Remaining native AArch64 scope is SIMD, including LD3/LD4
structure loads, MOVI/FMOV/UMOV/XTN and vector forms of shared handlers.
Inventory decoder/oracle forms before claiming that capability. Native-unsupported
PAC/AUT aliases, PSTATE forms and LDAXP/STLXP remain explicit source/decoder
limits. Solver/LLVM, lifecycle aliases and new release targets retain their
existing decisions. Whole-library migration is incomplete."""
    limits = """The corpus covers 108 input-only programs, 5,184 structured requests and 211
generated invalid requests; six public routes, eight mode combinations and
eleven callback configurations. All eight calibrated authenticated callers
execute the target block and RET across all six routes. Thirteen representative
system-register names include independent NZCV, TLS, counter and control state.
This does not claim every system-register encoding, arbitrary prepared operand
mutation, PAC cryptography, hardware privilege or concurrent barrier ordering.

The initial 4,771 cases were sealed before dispatch wiring. A native-only
supplement adds 624 cases with exact architectural ADR encodings after discovering
Keystone's displacement convention. Every initial input program, request and
expected result retains its bytes; the corpus remains an exact prefix. Both
seals and the supplemental receipt are retained and checked. Prepared block
routes compose the native per-instruction APIs. ADR-029 effect membership is
retained. No behavior difference, tolerance, source activation or gate waiver."""
    checkpoint = f"""# F4h: AArch64 system and authenticated control programs

Complete under ADR-123, 2026-11-25; claim `codex-f4h-2026-11-25` is done.

{capability}

{evidence}

[Validation](../aarch64-system-integration/validation.json) |
[Gate](../aarch64-system-integration/gate.json) |
[Coverage](../aarch64-system-integration/coverage.json) |
[Independent native model](../aarch64-system-integration/native-contracts.json) |
[Retained replays](../aarch64-system-integration/retained.json) |
[Affected gates](../aarch64-system-integration/affected-gates.json) |
[Preservation](../aarch64-system-integration/preservation.json) |
[Measured map](../aarch64-system-integration/PORT_MAP.md) |
[Source contracts](../research/aarch64-system-contracts.md) |
[Public Rust tests](../arm-context-core/tests/aarch64_system.rs).

{limits}

Reproduce using the retained Python/runtime environment from F4g:

```powershell
& $env:PYO3_PYTHON rust/aarch64-system-fixtures/native_contracts.py
& $env:PYO3_PYTHON rust/aarch64-system-fixtures/coverage.py
& $env:PYO3_PYTHON rust/aarch64-system-unit/verify.py
```

The verifier supports `--phase` and isolates DLL-loaded runs from builds.
Frozen programs replay without Keystone. Preserve historical recordings and
receipts; reproducible Cargo caches are excluded from entry-byte preservation.

{remaining}
"""
    (ROOT / "rust/aarch64-system-unit/CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    source = path.read_text(encoding="utf-8").removeprefix("# Handoff\n\n")
    source = source.replace("## Active handoff:", "## Previous handoff:", 1)
    path.write_text("# Handoff\n\n## Active handoff: F4h complete (ADR-123, 2026-11-25)\n\n"
        "Load rust-anything and [delivery-plan.md](delivery-plan.md).\n"
        "[Checkpoint](aarch64-system-unit/CHECKPOINT.md) | [Validation](aarch64-system-integration/validation.json).\n\n"
        + evidence + "\n\n" + remaining + "\n\nNo capability is currently claimed. Continue with one complete SIMD capability.\n"
        "Reproduce with `aarch64-system-unit/verify.py`; preserve historical evidence.\n\n" + source, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    source = path.read_text(encoding="utf-8")
    source = source.replace("Claimed by `codex-f4h-2026-11-25`", "Done, ADR-123; `codex-f4h-2026-11-25`", 1)
    source = source.replace("| F4 remaining ARM execution coverage | AArch64 first after F4g | System/control/authentication and SIMD before further ARM32. |",
        "| F4 remaining ARM execution coverage | AArch64 SIMD next | Vector and structure-load capability before further ARM32. |", 1)
    source = source.replace("ADR-122 is the latest completed implementation checkpoint.", "ADR-123 is the latest completed implementation checkpoint.\n\n" + evidence
        + "\n\n[Current checkpoint](aarch64-system-unit/CHECKPOINT.md).\n\n" + remaining
        + "\n\nThe following ADR-122 results are historical.", 1)
    source = source.replace("[Current checkpoint](aarch64-memory-unit/CHECKPOINT.md)", "[ADR-122 checkpoint](aarch64-memory-unit/CHECKPOINT.md)", 1)
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/DECISIONS.md"
    with path.open("a", encoding="utf-8") as stream:
        stream.write("\n## ADR-123: Deliver AArch64 system and authenticated control programs\n\n"
            "Status: accepted and implemented (2026-11-25).\n\n"
            "Context: The user continued rust-anything and reiterated capability-sized units.\n"
            "ADR-112 and ADR-122 retain AArch64-first scope.\n\nDecision: " + capability
            + "\n\n" + evidence + "\n\n" + limits + "\n\nConsequences: " + remaining + "\n")
    path = ROOT / "rust/delivery-plan.md"
    source = path.read_text(encoding="utf-8").replace("Other F4 families remain open.",
        "F4h is complete under ADR-123: [AArch64 system and authenticated control programs](aarch64-system-unit/CHECKPOINT.md).\nOther F4 families remain open.", 1)
    source = source.replace("remaining AArch64 system/control and SIMD groups", "remaining AArch64 SIMD group")
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/semantics-plan.md"
    source = path.read_text(encoding="utf-8").replace("[latest checkpoint](arm-field-unit/CHECKPOINT.md)", "[latest checkpoint](aarch64-system-unit/CHECKPOINT.md)", 1)
    source = source.replace("Planning checkpoint: 2026-11-21.", "F4g memory (ADR-122) and F4h system/authenticated control (ADR-123) are complete.\nAArch64 SIMD is next before further ARM32/Thumb coverage.\n\nPlanning checkpoint: 2026-11-21.", 1)
    path.write_text(source, encoding="utf-8")
    with (ROOT / "rust/GLOSSARY.md").open("a", encoding="utf-8") as stream:
        stream.write("\n- **AArch64 system/control capability**: F4h's 21 native address, system, barrier, fault and authenticated control handlers.\n"
            "- **AArch64 fault latch**: ISA-owned exception state reset after pre-IR; callback reentry may replace the outer returned fault.\n"
            "- **Native pointer authentication model**: signing preserves pointer identity, branches use the unmodified target and ignore modifiers.\n")
    path = ROOT / "rust/aarch64-system-plan.md"
    source = path.read_text(encoding="utf-8").replace("Claimed by `codex-f4h-2026-11-25`", "Complete under ADR-123; claim `codex-f4h-2026-11-25` is done", 1)
    path.write_text(source, encoding="utf-8")


if __name__ == "__main__":
    main()
