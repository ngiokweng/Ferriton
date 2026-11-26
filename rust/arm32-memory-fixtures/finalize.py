"""Publish the capability checkpoint only after every integration receipt passes."""

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/arm32-memory-integration"


def main():
    """Record final behavior, measured evidence and the remaining ARM32 handler inventory."""
    result = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert result["passed"] and result["gate"]["passed"]
    assert all(r["passed"] for r in result["workspace"].values())
    assert all(r["passed"] for r in result["affected_gates"].values())
    assert all(r["mismatches"] == 0 for r in result["shadows"].values())
    assert result["final_retained_rust"]["passed"]
    for name, wanted in result["source_sha256"].items():
        assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted, name
    bench = result["bench"][0]
    # The characterization adapter includes setup, JSON, traversal and native/Rust bridges.
    evidence = f'''All {result["cases"]:,} new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All {result["retained"]["adapters"]} retained native/Rust
corpora freshly match {result["retained"]["cases"]:,} cases; the final rebuilt Rust replay
matches {result["final_retained_rust"]["cases"]:,} cases across {result["final_retained_rust"]["adapters"]} adapters, bound to final source
and DLL hashes. All {len(result["affected_gates"])} retained execution/NOP gates pass.
Workspace fmt, locked offline all-target check, warnings-denied Clippy, all
{result["workspace"]["tests"]["passed_tests"]:,} tests and debug/release builds pass.
Twelve new public Rust tests and one transport test are included; the width
test independently checks 2,048 signed/unsigned results. Native-only byte and
integer models pass {result["native_contracts"]["independent_checks"]:,} checks.
The bridge-inclusive fixture benchmark measures {bench["original_ns"] / 1000:.3f} us native
versus {bench["rust_ns"] / 1000:.3f} us Rust ({bench["speedup"]:.2f}x). These numbers include setup,
JSON, AST observation and transport; they do not establish application speed.'''
    capability = '''The existing binding-free owner/scoped Instruction and BasicBlock processing
and prepared-semantics APIs execute ten additional native handlers:
LDRB/LDRH/LDRSB/LDRSH, STRB/STRH, LDRD/STRD and LDREX/STREX. ARM and Thumb
programs decode signed packet fields, copy two symbolic words, and perform
successful/failed/repeated exclusive word updates with native-equivalent taint,
condition/IT state, live-base writeback, callbacks and partial failures.

The port preserves signed-load pre-index comments, fixed-address pair reads,
LDRD's old-first-register second state update, unconditional tag updates,
failed STREX memory publication/taint and separately observed status/tag order.
No production crate, dependency, unsafe code or new public entry point is added.'''
    limits = '''The corpus contains 146 immutable input program entries, 8,840 structured requests and
211 generated invalid inputs. Six caller programs finish across all six public
routes; eight mode combinations and thirteen hook configurations are observed.
Every original recording, binding and historical receipt retains its entry
bytes or a shared-file before-image. No tolerance, known difference, source
activation or gate waiver is introduced. The initial 8,331 cases remain an exact
prefix; native-only STRH register post-index supplements add 720 cases. A recovered
setup attempt left three duplicate input aliases; their valid recordings and
the original aliases are all retained with procedural receipts, without rewriting
any expected output. Hardware atomicity, other exclusive
sizes and arbitrary prepared-operand mutations are outside this finite contract.'''
    remaining = '''AArch64 retains routes for all 175 native-dispatched IDs (ADR-124's finite
form limits still apply). ARM32 now routes 77 of 92 native-dispatched IDs.
F4j is complete; the 15 open ARM32 IDs are ADR, LDM/STM/STMIB/PUSH/POP,
TBB/TBH, PKHBT/PKHTB, SMLABB/SMLABT/SMLATB/SMLATT and UMAAL. Inventory a
coherent stack/multi-register or packed-integer capability next. Whole-library
migration remains incomplete; no capability is currently claimed. Solver/LLVM,
lifecycle aliases and release-target decisions retain their existing boundaries.'''
    checkpoint = f'''# F4j: ARM32/Thumb packet memory and exclusive updates complete

Complete under ADR-125 and `codex-f4j-2026-11-25`.

{capability}

{evidence}

[Validation](../arm32-memory-integration/validation.json) |
[Gate](../arm32-memory-integration/gate.json) |
[Coverage](../arm32-memory-integration/coverage.json) |
[Independent native models](../arm32-memory-integration/native-contracts.json) |
[ARM32 dispatch inventory](../arm32-memory-integration/arm32-dispatch-inventory.json) |
[Retained replays](../arm32-memory-integration/retained.json) |
[Final Rust replay](../arm32-memory-integration/final-rust-replay.json) |
[Affected gates](../arm32-memory-integration/affected-gates.json) |
[Preservation](../arm32-memory-integration/preservation.json) |
[Measured map](../arm32-memory-integration/PORT_MAP.md) |
[Source contracts](../research/arm32-memory-contracts.md) |
[Public Rust tests](../arm-context-core/tests/arm32_memory.rs).

{limits}

Reproduce with the retained CPython 3.14.6 runtime:

```powershell
$memoryPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
& $memoryPython rust/arm32-memory-fixtures/native_contracts.py
& $memoryPython rust/arm32-memory-fixtures/coverage.py
& $memoryPython rust/arm32-memory-fixtures/dispatch_inventory.py
& $memoryPython rust/arm32-memory-unit/verify.py
```

The verifier supports `--phase`; frozen replay requires no assembler.

{remaining}
'''
    target = ROOT / "rust/arm32-memory-unit/CHECKPOINT.md"
    assert not target.exists(), "Completion has already been published."
    target.write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    source = path.read_text(encoding="utf-8").removeprefix("# Handoff\n\n").replace("## Active handoff:", "## Previous handoff:", 1)
    path.write_text("# Handoff\n\n## Active handoff: F4j complete (ADR-125, 2026-11-25)\n\n"
        "[Checkpoint](arm32-memory-unit/CHECKPOINT.md) | [Validation](arm32-memory-integration/validation.json).\n\n"
        + evidence + "\n\n" + remaining + "\n\n" + source, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    source = path.read_text(encoding="utf-8").replace("Claimed by `codex-f4j-2026-11-25`", "Done, ADR-125; `codex-f4j-2026-11-25`", 1)
    source = source.replace("ADR-124 is the latest completed implementation checkpoint.", "ADR-125 is the latest completed implementation checkpoint.\n\n"
        + evidence + "\n\n[Current checkpoint](arm32-memory-unit/CHECKPOINT.md).\n\n" + remaining + "\n\nThe following ADR-124 results are historical.", 1)
    source = source.replace("| F4 remaining ARM execution coverage | Native AArch64 SIMD delivered | Inventory remaining ARM32/Thumb workloads; preserve finite native-form limits. |",
        "| F4 remaining ARM execution coverage | ARM32 packet memory delivered | 15 native ARM32 handlers remain; use the measured dispatch inventory. |", 1)
    path.write_text(source, encoding="utf-8")
    with (ROOT / "rust/DECISIONS.md").open("a", encoding="utf-8") as stream:
        stream.write("\n## ADR-125: Deliver ARM32/Thumb packet memory and exclusive updates\n\nStatus: accepted and implemented (2026-11-25).\n\n"
            "Context: The user authorized the next rust-anything unit and ARM/Thumb after native AArch64 completion. ADR-112's capability workflow applies.\n\nDecision: "
            + capability + "\n\n" + evidence + "\n\n" + limits + "\n\nConsequences: " + remaining + "\n")
    for filename in ("delivery-plan.md", "semantics-plan.md"):
        path = ROOT / "rust" / filename
        with path.open("a", encoding="utf-8") as stream:
            stream.write("\nF4j is complete under ADR-125: [ARM32 packet memory and exclusive updates](arm32-memory-unit/CHECKPOINT.md).\n"
                "AArch64 has 175/175 native handler routes; ARM32 has 77/92. Remaining forms and handler limits are recorded in the current MAP.\n")
    with (ROOT / "rust/GLOSSARY.md").open("a", encoding="utf-8") as stream:
        stream.write("\n- **ARM32 packet memory capability (F4j):** Native narrow, paired and word-exclusive memory programs through the six existing public execution routes; preserves symbolic/taint, conditional publication, writeback and callback effects. Hardware atomicity is outside this contract.\n")
    path = ROOT / "rust/arm32-memory-plan.md"
    path.write_text(path.read_text(encoding="utf-8").replace("Claim `codex-f4j-2026-11-25`, authorized", "Complete under ADR-125; claim `codex-f4j-2026-11-25`, authorized", 1), encoding="utf-8")
    print(evidence)


if __name__ == "__main__":
    main()
