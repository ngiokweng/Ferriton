"""Publish one AArch64 memory capability only after its integration evidence passes."""

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/aarch64-memory-integration"


def main():
    """Check receipts and current implementation bytes before marking the claim complete."""
    receipt = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert receipt["passed"] and receipt["gate"]["passed"]
    assert all(v["passed"] for v in receipt["workspace"].values())
    assert all(v["passed"] for v in receipt["affected_gates"].values())
    assert len(receipt["shadows"]) == 4 and all(v["mismatches"] == 0 for v in receipt["shadows"].values())
    assert receipt["coverage"]["passed"] and receipt["native_contracts"]["passed"]
    for name, wanted in receipt["source_sha256"].items():
        assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted, name
    cases, retained, bench = receipt["cases"], receipt["retained"], receipt["bench"][0]
    coverage, contracts = receipt["coverage"], receipt["native_contracts"]
    gates = len(receipt["affected_gates"])
    evidence = f"""All {cases:,} new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All {retained['adapters']} retained
adapters freshly match {retained['cases']:,} native/Rust cases; all {gates} affected
execution/NOP gates pass. The measured map has {receipt['map_adapters']} adapters and
{cases + retained['cases']:,} cases with unchanged recording source pins.
Sixteen public memory/monitor tests and one transport test join
{receipt['workspace']['tests']['passed_tests']:,} passing workspace tests. Workspace fmt,
locked offline all-target check, warnings-denied Clippy and debug/release builds pass.
Independent native models pass {contracts['independent_native_cases']:,} checks;
the public width test additionally checks 114 independent Rust results.
Characterization fixture timing is {bench['original_ns']/1000:.3f} us native versus
{bench['rust_ns']/1000:.3f} us Rust, {bench['speedup']:.2f}x including setup, observations,
JSON, traversal and bridge. This measures the fixture, not application speed."""
    capability = """Existing binding-free owner/scoped Instruction/BasicBlock processing and
prepared-semantics APIs now execute 62 additional AArch64 memory handlers.
Together with the existing LDR/STR, all 64 native non-structure memory handlers
are covered: byte/halfword/signed loads, unscaled/unprivileged/acquire/release,
register pairs and exclusive load/store sequences. Single and pair transfers
include the decoded B/H/S/D/Q forms of LDR/STR, LDUR/STUR and LDNP/LDP/STNP/STP.
Public programs parse signed packets, transform/copy pairs with writeback,
copy symbolic Q-register pairs and run exclusive increment/retry sequences.

Native literal LDRSW keeps its eight-byte access and discarded-byte taint;
pair loads publish both destinations before applying whole-access taint.
Exclusive stores snapshot the existing byte monitor before source callbacks,
read sources on failure, publish status before optional memory, and clear only
the requested range before PC. Partial failures retain completed effects and
monitor state. Shared writeback preserves live base/LEA/callback staging.
CallbackContext now forwards set_memory_taint to the actual owner. CPU monitor
storage is reused; no new production dependency or unsafe code is added.
ARM32 production execution is unchanged."""
    remaining = """F1-F3 and F4a-F4g are delivered. The current priority is completion of
AArch64 before further ARM32/Thumb porting, using capability-sized units.
Remaining AArch64 groups include ADR/ADRP, system/barrier/fault behavior,
authentication/control forms and SIMD (including LD3/LD4 structure loads and
vector forms of shared handlers). Source and oracle/decoder support must be
inventoried before claiming each group. LDAXP/STLXP have enum values but no
native dispatch. Solver/LLVM, active lifecycle aliases and new release targets
retain their existing scope decisions. Whole-library migration is incomplete."""
    checkpoint = f"""# F4g: AArch64 memory programs

Complete under ADR-122, 2026-11-25; claim `codex-f4g-2026-11-25` is done.

## Public capability

{capability}

Production: `arm-context-core/src/execution_memory.rs`,
`execution_memory_load.rs`, `execution_memory_store.rs`, AArch64 dispatch,
CPU monitor forwarding and scoped memory-taint forwarding.
[Public memory workloads](../arm-context-core/tests/aarch64_memory.rs) |
[Exclusive/partial-failure contracts](../arm-context-core/tests/aarch64_memory_exclusive.rs).

## Fresh evidence

{evidence}

[Validation](../aarch64-memory-integration/validation.json) |
[Gate](../aarch64-memory-integration/gate.json) |
[Retained corpora](../aarch64-memory-integration/retained.json) |
[Affected gates](../aarch64-memory-integration/affected-gates.json) |
[Coverage](../aarch64-memory-integration/coverage.json) |
[Independent native models](../aarch64-memory-integration/native-contracts.json) |
[Measured map](../aarch64-memory-integration/PORT_MAP.md) |
[Preservation](../aarch64-memory-integration/preservation.json).

## Oracle and finite evidence

All {coverage['programs']} input-only programs succeed against pinned native Triton
`0ff0315021c416995e169334b25eb84f818caaeb`; all observations repeat exactly and
were sealed before dispatch wiring. There are {coverage['valid_requests']:,} structured
requests and {coverage['generated_invalid']} generated invalid requests. Six public routes,
eight mode combinations and twelve callback configurations cover boundary
values, symbolic memory/registers, taint, replacement roots, reentry, base
mutation and partial failures. The corpus observes memory bytes, memory taint,
symbolic memory expressions, register/path state, instruction AST/effects and
callback order. Independent Python byte/mask/sign/monitor models cover every
program; public tests cover high Q-register bits and literal discarded-byte taint.

Prepared block routes compose native per-instruction APIs because the Python
wrapper has no matching prepared-block overload. ADR-029 retains all equivalent
effect members without allocator pointer order. LD3/LD4/replicate structure
loads and non-memory vector handlers remain for the SIMD capability. These
fixtures do not claim all SP/zero/overlapping-register encodings, arbitrary
prepared operand/graph mutations, all aligned/array memory mode combinations,
or unsupported LDAXP/STLXP. Existing shared memory-mode suites are retained
regressions. No concurrency/real hardware memory-order model is invented.

Historical sources, recordings, bindings and receipts retain entry bytes or
exact before-images. Reproducible Cargo caches are excluded. No behavior
difference, tolerance, gate waiver or source activation occurs.
[Load source contracts](../research/aarch64-memory-load-contracts.md) |
[Store/monitor source contracts](../research/aarch64-memory-store-contracts.md).

## Reproduce

```powershell
$memoryPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$memoryPythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$memoryPythonRoot/python.exe"
& "$memoryPythonRoot/python.exe" rust/aarch64-memory-fixtures/native_contracts.py
& "$memoryPythonRoot/python.exe" rust/aarch64-memory-fixtures/coverage.py
& "$memoryPythonRoot/python.exe" rust/aarch64-memory-unit/verify.py
```

Verifier phases accept `--phase`. Use separate processes for DLL-loaded checks
and compilation. The only assembler requirement is fixture regeneration;
sealed bytecodes replay without Keystone. Preserve prior milestone receipts.

## Remaining scope

{remaining}
"""
    (ROOT / "rust/aarch64-memory-unit/CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/DECISIONS.md"
    source = path.read_text(encoding="utf-8")
    if "## ADR-122:" not in source:
        source += f"\n## ADR-122: Prioritize AArch64 and deliver its memory programs\n\nStatus: accepted and implemented (2026-11-25).\n\nContext: The user continued rust-anything, requested capability-sized units\nand explicitly prioritized full AArch64 migration before further 32-bit work.\n\nDecision: Follow that architecture order. AArch64 W-register forms belong to\nthe 64-bit architecture and remain included. Deliver related handlers and\ncallers together under ADR-112.\n\n{capability}\n\n{evidence}\n\n[Checkpoint](aarch64-memory-unit/CHECKPOINT.md) |\n[Validation](aarch64-memory-integration/validation.json).\nThe checkpoint states the finite coverage and preservation boundaries.\nNo behavior difference, tolerance or activation is introduced.\n\nConsequences: {remaining}\n"
        path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    source = path.read_text(encoding="utf-8")
    source = source.replace("| F4g: AArch64 memory programs | Claimed by `codex-f4g-2026-11-25` | [Acceptance, dependencies and impact](aarch64-memory-plan.md). |",
        "| F4g: AArch64 memory programs | Done, ADR-122; `codex-f4g-2026-11-25` | [Public workloads and validation](aarch64-memory-unit/CHECKPOINT.md). |")
    source = source.replace("| F4 remaining ARM execution coverage | Open after F4f | Other handler groups require coherent workloads and shared dependencies. |",
        "| F4 remaining ARM execution coverage | AArch64 first after F4g | System/control/authentication and SIMD before further ARM32. |")
    note = f"ADR-122 is the latest completed implementation checkpoint.\n\n{evidence}\n\n[Current checkpoint](aarch64-memory-unit/CHECKPOINT.md).\n\n{remaining}\n\nThe following ADR-121 results are historical.\n\n"
    source = source.replace("ADR-121 is the latest completed implementation checkpoint.", note + "ADR-121 was completed previously.", 1)
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    source = path.read_text(encoding="utf-8")
    handoff = f"""## Active handoff: F4g complete (ADR-122, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
F4g is complete under `codex-f4g-2026-11-25`.
[Checkpoint](aarch64-memory-unit/CHECKPOINT.md) |
[Validation](aarch64-memory-integration/validation.json).

{evidence}

{remaining}

Continue with one coherent AArch64 capability. Keep further ARM32/Thumb work
deferred until AArch64 is complete. No capability is currently claimed.
Reproduce with `aarch64-memory-unit/verify.py`; preserve historical recordings,
bindings and receipts. No activation, known difference or tolerance.

"""
    source = source.replace("## Active handoff: F4f complete", "## Previous handoff: F4f complete", 1)
    path.write_text(source.replace("# Handoff\n\n", "# Handoff\n\n" + handoff, 1), encoding="utf-8")
    path = ROOT / "rust/delivery-plan.md"
    source = path.read_text(encoding="utf-8")
    source = source.replace("Other F4 families remain open.", "F4g is complete under ADR-122: [AArch64 memory programs](aarch64-memory-unit/CHECKPOINT.md).\nOther F4 families remain open.", 1)
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/semantics-plan.md"
    source = path.read_text(encoding="utf-8")
    source += "\nF4g is complete under ADR-122: [AArch64 memory programs](aarch64-memory-unit/CHECKPOINT.md).\nContinue AArch64 system/control/authentication and SIMD before further ARM32,\nusing one capability claim under ADR-112.\n"
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/GLOSSARY.md"
    source = path.read_text(encoding="utf-8")
    source += "\n- **AArch64 memory programs**: F4g's 64 native non-structure transfer handlers,\n  shared live writeback and reused per-byte exclusive monitor. Native reservation\n  success requires any tagged byte in the access; ordinary stores retain tags.\n- **AArch64-first delivery**: finish AArch64 capability groups before additional\n  ARM32/Thumb coverage; W-register forms remain AArch64. ADR-122.\n"
    path.write_text(source, encoding="utf-8")
    path = ROOT / "rust/aarch64-memory-plan.md"
    source = path.read_text(encoding="utf-8").replace("Claimed by `codex-f4g-2026-11-25`", "Complete under ADR-122; claim `codex-f4g-2026-11-25` is done")
    path.write_text(source, encoding="utf-8")
    print(evidence)


if __name__ == "__main__":
    main()
