"""Publish F3 documentation only after its measured milestone has passed."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def read(name):
    """Load one current milestone receipt."""
    return json.loads((ROOT / "rust/arm32-execution-integration" / name).read_text(encoding="utf-8"))


def edit(name, old, new):
    """Replace a unique current-state paragraph without rewriting historical evidence."""
    path = ROOT / "rust" / name
    text = path.read_text(encoding="utf-8")
    assert text.count(old) == 1, (name, old)
    path.write_text(text.replace(old, new), encoding="utf-8")


def main():
    """Mark one complete capability done using fresh gate, replay and build receipts."""
    result = read("validation.json")
    assert result["passed"] and result["gate"]["passed"]
    assert all(v["passed"] for v in result["workspace"].values())
    assert all(v["passed"] for v in result["affected_gates"].values())
    assert all(v["mismatches"] == 0 for v in result["shadows"].values())
    cases, retained = result["cases"], result["retained"]
    adapters = result["map_adapters"]
    total = cases + retained["cases"]
    tests = result["workspace"]["tests"]["passed_tests"]
    bench = result["bench"][0]
    native_us, rust_us = bench["original_ns"] / 1000, bench["rust_ns"] / 1000
    speed = bench["speedup"]
    evidence = f"""All {cases:,} new cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All {retained['adapters']} retained adapters freshly match
{retained['cases']:,} cases. Affected F1/F2/NOP/ARM32 gates pass 12/12;
the measured map has {adapters} adapters/{total:,} cases with unchanged recording
source pins. Fourteen public capability tests, two shift tests and one
transport test join {tests:,} passing workspace tests; fmt/check/Clippy and
debug/release builds pass. Isolated fixture averages are {native_us:.3f} us
native versus {rust_us:.3f} us Rust, {speed:.2f}x including setup, observations,
JSON, traversal and bridge. This is not an application-speed claim."""
    checkpoint = f"""# F3: usable ARM32/Thumb program execution

Complete under ADR-115, 2026-11-25. Claim `codex-f3-2026-11-25` is done.
Follow [ADR-112's capability delivery policy](../delivery-plan.md).

## Public capability

The binding-free owner/scoped Instruction/BasicBlock processing and prepared
semantics APIs now execute MOV/MOVW/MOVT, ADD/ADDW, SUB/SUBW, CMP/CMN,
word LDR/STR, B/BL/BLX/BX, CBZ/CBNZ, IT and decoded LSL/LSR forms. Existing
NOP/common IR remains shared. [Public Rust workloads](../arm-context-core/tests/arm32_execution.rs)
load, compute and store symbolic/tainted data; call and return across both
ARM/Thumb mode transitions; check all ARM condition truth tables and IT
flag suppression; preserve PC pipeline offsets, raw-PC links and partial
failures. Consumer code follows concrete PC around the public entry points.

Conditional instructions retain native old-value ITEs, eager reads and
expression publication even when false. Flags retain native order and
conditional taint; CBNZ preserves its inverted condition-taken quirk. BL
publishes LR then PC before taint and mode exchange. Source-PC values retain
the ordinary read callback/effect before their instruction-relative AST.
IT state stays in the existing decoder; its execution handler only advances
PC. Shift carry retains the native 65-bit AST and carry-read timing.

Production changes are in `arm-context-core/src/execution_arm32.rs`,
`execution_arm32_dataflow.rs` and the existing shared dispatch. The existing
AArch64 condition/path helpers gain only sibling visibility. No production
dependency or unsafe code is added. Malformed shift metadata and callbacks
that shrink prepared operands return safe errors; two regression tests
reproduce the previously possible Rust panics.

## Fresh evidence

{evidence}

The input-only fixture set has 118 programs and 13,452 valid requests, plus
211 generated invalid-input cases. Every final native recording repeats
exactly. Public condition tests independently check 240 flag/condition
combinations; focused shift tests cover counts 0/1/31/32/33/255 and the
mandatory carry-read failure. Native cases and public tests are finite
regression evidence, not full ISA or graph/destructor equivalence.

[Validation](../arm32-execution-integration/validation.json) |
[Gate](../arm32-execution-integration/gate.json) |
[Retained corpora](../arm32-execution-integration/retained.json) |
[Affected gates](../arm32-execution-integration/affected-gates.json) |
[Measured map](../arm32-execution-integration/PORT_MAP.md) |
[Preservation](../arm32-execution-integration/preservation.json).

## Oracle and preservation boundary

Native fixtures invoke pinned solver-free Triton. Prepared block semantics
use the source-derived IrBuilder loop around native instruction handlers
because Python lacks that overload. Native and Rust share input-only
bytecodes and observable serializers; neither computes expected execution
results for the other. Source research is in
[data-flow contracts](../research/arm32-dataflow-contracts.md) and
[control-flow contracts](../research/arm32-controlflow-contracts.md).

An initial native repeat exposed allocator-dependent ordering of multiple
effect nodes with the same key. Its adapter/recording/source pin remain in
`arm32-execution-fixtures/preflight-pointer-order/`, excluded from final
counts. The final serializer applies ADR-029's accepted equivalent-key
membership rule, retaining all members and values in deterministic order.
Callback, expression, path and state-change order remain exact. The final
recording/generated bindings were sealed before wiring execution dispatch.
No expected mismatch was waived and no float tolerance or new normalization
contract was introduced.

Historical recordings, bindings, verifier receipts and the dirty entry
boundary retain bytes or exact approved before-images. Affected historical
gates run in isolated copies, using current production dependencies without
rewriting old receipts. Only the verification package is added to the
lockfile. Unit gate's error scan covers the catching transport; direct
public tests and partial-state observations additionally cover core errors.

## Remaining scope

Three execution capabilities are complete. F4, remaining ARM execution
coverage, is next proposed and unclaimed. Other native handlers, other
shifts, byte/halfword/multi-register/exclusive memory, SIMD, suspended
aliases/active lifecycle, solver/LLVM and additional targets remain open.
General entry points keep explicit errors for unported instructions and
malformed prepared operands. No source binding is activated.

## Reproduce

```powershell
$f3PythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f3PythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f3PythonRoot/python.exe"
& "$f3PythonRoot/python.exe" rust/arm32-execution-unit/verify.py
```

The verifier supports separate `--phase` commands for diagnosis. Preserve
historical receipts; use focused checks during development and the full
verifier at the capability integration milestone.
"""
    (ROOT / "rust/arm32-execution-unit/CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    edit("arm32-execution-plan.md", "Claim: `codex-f3-2026-11-25`, in progress", "Claim: `codex-f3-2026-11-25`, complete under ADR-115")
    edit("MAP.md", "| F3: ARM32/Thumb program execution | Claimed by `codex-f3-2026-11-25`; in progress | [Acceptance, coverage, dependencies and test impact](arm32-execution-plan.md). |",
         "| F3: ARM32/Thumb program execution | Done, ADR-115; `codex-f3-2026-11-25` | [Usable programs and validation](arm32-execution-unit/CHECKPOINT.md). |\n| F4: Remaining ARM execution coverage | Proposed; not claimed | Group remaining native handlers by coherent workloads and shared dependencies. |")
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8")
    start, end = text.index("ADR-114 is the latest"), text.index("The following entries")
    text = text[:start] + "ADR-115 is the latest completed implementation checkpoint.\n" + evidence + "\nThree execution capabilities, F1-F3, are complete; whole-library migration\nremains open. See [validation](arm32-execution-integration/validation.json).\n" + text[end:]
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    old = path.read_text(encoding="utf-8").removeprefix("# Handoff\n\n")
    old = old.replace("## Active handoff: F2", "### F2", 1).replace("\n## Historical handoffs\n", "\n", 1)
    handoff = f"""# Handoff

## Active handoff: F3 complete (ADR-115, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md). F3, ARM32/Thumb
program execution, is complete under `codex-f3-2026-11-25`. F1-F3 are the
three completed execution capabilities.

[Checkpoint](arm32-execution-unit/CHECKPOINT.md) |
[Validation](arm32-execution-integration/validation.json) |
[Measured map](arm32-execution-integration/PORT_MAP.md).

Public Rust owner/scoped instruction and block processing/prepared APIs now
execute coherent ARM/Thumb integer, word-memory and conditional-control
programs, including IT and bidirectional mode-switch call/return. Preserve
native conditional ITE/taint, PC/LR/callback order and CBNZ taken quirks.
The checkpoint states exact forms, oracle boundaries and finite coverage.

{evidence}

F4, remaining ARM execution coverage, is next proposed and unclaimed. Use
one capability claim/delivery under ADR-112. Other handlers, solver/LLVM,
suspended aliases/active lifecycle and new targets remain open. Reproduce
with `arm32-execution-unit/verify.py` as documented in the checkpoint.
Preserve historical artifacts and the entry dirty boundary. ADR-029's
equivalent-key effect membership rule stabilizes the new observations;
the preflight is retained. No known difference, tolerance or source
activation was introduced.

## Historical handoffs

"""
    path.write_text(handoff + old, encoding="utf-8")
    edit("DECISIONS.md", "Latest completed capability: [F1 / ADR-113](aarch64-dataflow-unit/CHECKPOINT.md).",
         "Latest completed capability: [F3 / ADR-115](arm32-execution-unit/CHECKPOINT.md).")
    path = ROOT / "rust/DECISIONS.md"
    with path.open("a", encoding="utf-8") as stream:
        stream.write(f"""
## ADR-115: Implement coherent ARM32/Thumb program execution

Status: accepted and implemented (2026-11-25).

Context: The user continued with rust-anything after F2 proposed F3.
ADR-112 treats its related handlers, entry points and acceptance workloads
as one capability; routine internal steps need no separate checkpoint.

Decision: Extend the existing binding-free owner/scoped execution APIs
with ARM32/Thumb MOV/MOVW/MOVT, ADD/ADDW, SUB/SUBW, CMP/CMN, word LDR/STR,
B/BL/BLX/BX, CBZ/CBNZ, IT and decoded LSL/LSR forms. Reuse the existing
decoder, AST, symbolic factories, taint, paths and common IR. Preserve
native conditional old-value reads/ITEs, flag updates, raw-PC BL links,
delayed mode exchange and CBNZ's inverted taken flag. Prepared malformed
metadata and callback-shrunk operands return safe errors. Add no production
dependency or unsafe code.

{evidence}

[Checkpoint](arm32-execution-unit/CHECKPOINT.md) |
[Validation](arm32-execution-integration/validation.json) |
[Measured map](arm32-execution-integration/PORT_MAP.md).

Oracle boundary: prepared blocks use the source-derived IrBuilder loop
around real native handlers. ADR-029's existing equivalent-key membership
rule stabilizes pointer-tied effect observations, retaining every node and
value; the initial preflight remains separately preserved. Final recordings
repeat exactly and are sealed before dispatch wiring. Historical artifacts
retain bytes or exact approved before-images. No expected mismatch,
tolerance, known difference or source activation changes.

Consequences: F1-F3 are complete. F4, remaining ARM execution coverage,
is next proposed/unclaimed. Other shifts and native handlers, SIMD,
byte/halfword/multi-register/exclusive memory, suspended aliases/active
lifecycle, solver/LLVM and new targets remain open. Finite recordings and
tests do not establish full ISA or graph/destructor equivalence.
""")
    edit("delivery-plan.md", "F3-F4 remain proposed. Use MAP for the current claim and implementation state.",
         "F3 is complete under ADR-115: [ARM32/Thumb programs](arm32-execution-unit/CHECKPOINT.md).\nF4 remains proposed. Use MAP for the current claim and implementation state.")
    edit("delivery-plan.md", "F3-F4 remain proposed. Source inventory at each capability's start must", "F3 is complete; F4 remains proposed. Source inventory at each capability's start must")
    edit("delivery-plan.md", "| F3: ARM32/Thumb program execution |", "| F3: ARM32/Thumb program execution — complete, ADR-115 |")
    edit("semantics-plan.md", "are complete. F3 ARM32/Thumb program execution is next proposed/unclaimed;\nsee the [latest checkpoint](aarch64-controlflow-unit/CHECKPOINT.md).",
         "and F3 ARM32/Thumb program execution (ADR-115) are complete. F4 remaining\nARM execution coverage is next proposed/unclaimed; see the\n[latest checkpoint](arm32-execution-unit/CHECKPOINT.md).")
    path = ROOT / "rust/GLOSSARY.md"
    with path.open("a", encoding="utf-8") as stream:
        stream.write("""| Conditional ARM destination | Native ITE retains the old value and publishes effects even for a false condition | Shared live ARM32 conditional destination and taint helpers, ADR-115 |
| Instruction set selection bit | Target bit zero selects Thumb for register exchange; immediate exchange toggles mode | ARM32 PC clearing and delayed `set_thumb`, ADR-115 |
| Raw-PC link | BL computes LR from the physical PC plus size, OR current Thumb, before publishing PC | ARM32 BL/BLX shared factories, ADR-115 |
| Thumb IT execution | Decoder retains condition schedule and suppresses eligible narrow flag writes; handler only advances PC | Existing decoder plus shared execution PC tail, ADR-115 |
""")
    print(f"F3 complete: {cases}/{cases} cases; {tests} workspace tests; {adapters} adapters/{total} total cases; {speed:.2f}x fixture timing.")


if __name__ == "__main__":
    main()
