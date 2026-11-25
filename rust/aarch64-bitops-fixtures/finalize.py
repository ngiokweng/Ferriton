"""Publish an F4a checkpoint only from successful, freshly measured receipts."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/aarch64-bitops-integration"


def edit(name, old, new):
    """Replace one current status statement without rewriting historical evidence."""
    path = ROOT / "rust" / name
    source = path.read_text(encoding="utf-8")
    assert source.count(old) == 1, (name, old)
    path.write_text(source.replace(old, new, 1), encoding="utf-8")


def main():
    """Record the delivered capability, measured limits and next open workloads."""
    receipt = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert receipt["passed"] and receipt["gate"]["passed"]
    assert all(v["passed"] for v in receipt["workspace"].values())
    assert all(v["passed"] for v in receipt["affected_gates"].values())
    assert all(v["mismatches"] == 0 for v in receipt["shadows"].values())
    coverage = json.loads((AUDIT / "coverage.json").read_text(encoding="utf-8"))
    assert coverage["passed"] and len(coverage["new_native_handler_ids"]) == 18
    cases = receipt["cases"]
    retained = receipt["retained"]
    adapters = receipt["map_adapters"]
    total = cases + retained["cases"]
    tests = receipt["workspace"]["tests"]["passed_tests"]
    bench = receipt["bench"][0]
    evidence = f"""All {cases:,} new cases match; gate passes 12/12 and all four shadow
modes have zero mismatches. All {retained['adapters']} retained adapters freshly match
{retained['cases']:,} native/Rust cases; affected F1/F2/F3/NOP gates pass 12/12.
The measured map has {adapters} adapters/{total:,} cases with unchanged recording
source pins. Thirteen public capability tests and one transport test join
{tests:,} passing workspace tests. Fmt, locked offline all-target check,
warnings-denied Clippy and debug/release builds pass. Isolated fixtures average
{bench['original_ns'] / 1000:.3f} us native versus {bench['rust_ns'] / 1000:.3f} us Rust,
{bench['speedup']:.2f}x including setup, observations, JSON, traversal and bridge.
This measures the characterization fixture, not application speed."""
    capability = """The binding-free owner/scoped Instruction/BasicBlock processing and prepared
semantics APIs now execute scalar W/X AND/ANDS, BIC/BICS, EOR/EON, ORR/ORN,
MVN, ASR/LSL/LSR/ROR, EXTR, CLS/CLZ, RBIT, REV/REV16/REV32. Complete public
programs load, mix, rotate, mask and store symbolic/tainted data, branch on
logical flags and permute bytes. Both immediate and variable decoded shifts
are supported. REV32 is scalar X only; SIMD/REV64 and general bitfields
remain outside this capability. No new public entry point is required.

Logical flags use the actual returned destination expression and native
C/N/V/Z publication order. EXTR's offset is metadata without an immediate
read effect. ROR preserves the existing symbolic-index rotation mode, and
CLZ/CLS retain the native nested ASTs. Source/destination taint is queried
after publication callbacks; callback failures preserve completed stages.
Existing safe borrow, malformed prepared operand and migration-domain
errors remain explicit. No production dependency or unsafe code is added."""
    links = """[Validation](../aarch64-bitops-integration/validation.json) |
[Gate](../aarch64-bitops-integration/gate.json) |
[Retained corpora](../aarch64-bitops-integration/retained.json) |
[Affected gates](../aarch64-bitops-integration/affected-gates.json) |
[Handler coverage](../aarch64-bitops-integration/coverage.json) |
[Measured map](../aarch64-bitops-integration/PORT_MAP.md) |
[Preservation](../aarch64-bitops-integration/preservation.json)."""
    remaining = """F1-F3 and F4a are delivered. F4's other ARM instruction families remain
open, including ARM32 logical/other shifts, arithmetic/multiply/divide,
general bitfields, conditional selects, additional memory handlers and SIMD.
Solver/LLVM, active lifecycle/suspended aliases and new targets remain open.
Whole-library migration is incomplete. Continue with one coherent workload
capability under ADR-112 and load rust-anything."""
    checkpoint = f"""# F4a: AArch64 bit manipulation programs

Complete under ADR-116, 2026-11-25; claim `codex-f4a-2026-11-25` is done.

## Public capability

{capability}

Production: `arm-context-core/src/execution_bitops.rs` and shared dispatch
in `execution.rs`. [Public workloads](../arm-context-core/tests/aarch64_bitops.rs)
also cover independently calculated integer results for both widths,
boundary counts, symbolic count policy, byte order, callback-scoped prepared
execution, replacement roots, callback-shrunk operands and partial failures.
The retained migration-gap test now uses still-unported MUL; its assertion
and exact previous source are preserved.

## Fresh evidence

{evidence}

{links}

## Oracle and coverage limits

The 185 immutable input programs provide 22,200 valid native requests plus
211 generated invalid inputs. Every native recording repeated exactly
before production changes. Ground truth is the pinned solver-free Triton
revision `0ff0315021c416995e169334b25eb84f818caaeb`. Prepared block routes use
the source-derived IrBuilder loop over real native handlers because Python
does not expose that overload. Both sides share input bytecodes and observation
serialization, not computed execution results. ADR-029's accepted equivalent-key
membership rule retains every effect node/value without allocator pointer order.

The corpus checks full ASTs/effects, flags, register/memory state, taint,
paths and callback order, including failures and replacements. Symbolic
rotation policy is recorded with the mode enabled; the recording's count
register is concrete, while a public Rust test additionally checks a symbolized
count. Arbitrary callback metadata edits, full graph/destructor lifetimes,
all possible aliases and exhaustive input equivalence are not established.
The gate's error scan covers the catching transport; direct public error
tests and recorded partial states complement it.

Historical cases, generated bindings, receipts and the dirty entry boundary
retain bytes or exact approved before-images. No tolerance, known difference,
waiver, source activation or expected-result edit occurs. Research:
[logical contracts](../research/aarch64-bitops-logical-contracts.md) and
[transform contracts](../research/aarch64-bitops-transform-contracts.md).

## Reproduce

```powershell
$f4PythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f4PythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f4PythonRoot/python.exe"
& "$f4PythonRoot/python.exe" rust/aarch64-bitops-unit/verify.py
```

Standalone phases are available through `--phase`. Keep compilation and
DLL-loaded checks in separate processes and preserve historical receipts.
The unit gate's absent unit-local lockfile warning is covered by the root
locked offline workspace checks.

## Remaining scope

{remaining}
"""
    (ROOT / "rust/aarch64-bitops-unit/CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    (ROOT / "rust/aarch64-bitops-unit/README.md").write_text(
        "# AArch64 bit manipulation characterization\n\n"
        "Verification seam over the binding-free Context execution APIs.\n"
        "See [the checkpoint](CHECKPOINT.md) for supported forms, measured results,\n"
        "reproduction and finite coverage limits. Production does not load Python.\n", encoding="utf-8")
    edit("MAP.md", '| F4a: AArch64 bit manipulation programs | Claimed by `codex-f4a-2026-11-25` | [Capability, acceptance programs, dependencies and test impact](aarch64-bitops-plan.md). |',
        '| F4a: AArch64 bit manipulation programs | Done, ADR-116; `codex-f4a-2026-11-25` | [Usable workloads and validation](aarch64-bitops-unit/CHECKPOINT.md). |')
    edit("MAP.md", "ADR-115 is the latest completed implementation checkpoint.",
        "ADR-116 is the latest completed implementation checkpoint.\n\n" + evidence +
        "\n\nF1-F3 and F4a are delivered; remaining F4 families stay open.\n"
        "[Current checkpoint](aarch64-bitops-unit/CHECKPOINT.md).\n\n"
        "The following ADR-115 results are historical.\nADR-115 completed F3.")
    path = ROOT / "rust/HANDOFF.md"
    source = path.read_text(encoding="utf-8")
    assert source.startswith("# Handoff\n\n## Active handoff: F3")
    source = source.replace("## Active handoff: F3", "## Previous handoff: F3", 1)
    handoff = f"""## Active handoff: F4a complete (ADR-116, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md). F4a, AArch64 bit
manipulation programs, is complete under `codex-f4a-2026-11-25`.

[Checkpoint](aarch64-bitops-unit/CHECKPOINT.md) |
[Validation](aarch64-bitops-integration/validation.json) |
[Measured map](aarch64-bitops-integration/PORT_MAP.md).

{evidence}

{remaining}

Reproduce with `aarch64-bitops-unit/verify.py` as documented in its checkpoint.
Preserve the sealed native observations, historical receipts and entry dirty
boundary. No known differences, tolerances or source activation were introduced.

"""
    path.write_text("# Handoff\n\n" + handoff + source.removeprefix("# Handoff\n\n"), encoding="utf-8")
    path = ROOT / "rust/DECISIONS.md"
    with path.open("a", encoding="utf-8") as stream:
        stream.write(f"""
## ADR-116: Deliver AArch64 bit manipulation programs

Status: accepted and implemented (2026-11-25).

Context: The user continued rust-anything after F3 proposed remaining ARM
coverage. ADR-112 groups related handlers and their caller workloads into
usable capabilities. F4a is the first coherent family within F4, not a
claim that all remaining ARM semantics are complete.

Decision: {capability}

{evidence}

[Checkpoint](aarch64-bitops-unit/CHECKPOINT.md) |
[Validation](aarch64-bitops-integration/validation.json).

The checkpoint states exact native/shared oracle boundaries, finite input
coverage and preservation receipts. No behavior difference, float tolerance,
expected-result edit or source activation was introduced.

Consequences: {remaining}
""")
    edit("DECISIONS.md", "Latest completed capability: [F3 / ADR-115](arm32-execution-unit/CHECKPOINT.md).",
         "Latest completed capability: [F4a / ADR-116](aarch64-bitops-unit/CHECKPOINT.md).")
    edit("delivery-plan.md", "F4 remains proposed. Use MAP for the current claim and implementation state.",
         "F4a is complete under ADR-116: [AArch64 bit manipulation programs](aarch64-bitops-unit/CHECKPOINT.md).\n"
         "Other F4 families remain open. Use MAP for the current claim and implementation state.")
    edit("delivery-plan.md", "F3 is complete; F4 remains proposed. Source inventory at each capability's start must",
         "F3 and F4a are complete; other F4 families remain open. Source inventory at each capability's start must")
    edit("semantics-plan.md", "F4 remaining\nARM execution coverage is next proposed/unclaimed; see the\n[latest checkpoint](arm32-execution-unit/CHECKPOINT.md).",
         "F4a AArch64 bit manipulation programs (ADR-116) is also complete. Other F4\n"
         "instruction families remain open; see the\n[latest checkpoint](aarch64-bitops-unit/CHECKPOINT.md).")
    path = ROOT / "rust/GLOSSARY.md"
    with path.open("a", encoding="utf-8") as stream:
        stream.write("| Native scalar bit transform | Logical, shift, rotation, scan and permutation ASTs with ordered live expression publication | AArch64 `execution_bitops.rs`, ADR-116 |\n")
    edit("aarch64-bitops-plan.md", 'Claim: `codex-f4a-2026-11-25`, in progress following the user\'s continuation',
         'Claim: `codex-f4a-2026-11-25`, complete under ADR-116 following the user\'s continuation')
    print(f"F4a complete: {cases}/{cases}; {tests} workspace tests; {adapters} adapters/{total} cases; {bench['speedup']:.2f}x fixture speedup")


if __name__ == "__main__":
    main()
