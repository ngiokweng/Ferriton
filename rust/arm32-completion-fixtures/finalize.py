"""Publish the ARM32 completion checkpoint only when all milestone evidence passes."""

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/arm32-completion-integration"


def main():
    """Update the capability map and handoff from measured final receipts."""
    result = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert result["passed"] and result["gate"]["passed"]
    assert all(row["passed"] for row in result["workspace"].values())
    assert all(row["passed"] for row in result["affected_gates"].values())
    assert all(row["mismatches"] == 0 for row in result["shadows"].values())
    for name, wanted in result["source_sha256"].items():
        assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted, name
    gate_checks = len(result["gate"]["checks"])
    bench = result["bench"][0]
    evidence = f'''All {result["cases"]:,} recorded cases match; gate passes {gate_checks}/{gate_checks}.
Four shadow modes have zero mismatches. All {result["retained"]["adapters"]} retained native/Rust
corpora freshly match {result["retained"]["cases"]:,} cases; final rebuilt Rust replay matches
{result["final_retained_rust"]["cases"]:,} cases across {result["final_retained_rust"]["adapters"]} adapters, bound to final source
and DLL hashes. All {len(result["affected_gates"])} retained execution/NOP gates pass.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
{result["workspace"]["tests"]["passed_tests"]:,} tests and debug/release builds pass.
Twelve new public Rust tests and one transport test are included. Public integer
models check 512 signed products, 64 UMAAL word results and 64 packed results;
native-only integer/byte models pass {result["native_contracts"]["independent_checks"]:,} checks.
The bridge-inclusive fixture benchmark measures {bench["original_ns"] / 1000:.3f} us native
versus {bench["rust_ns"] / 1000:.3f} us Rust ({bench["speedup"]:.2f}x), including setup,
JSON, AST observations and transport. This does not establish application speed.'''
    capability = '''The existing binding-free owner/scoped Instruction and BasicBlock processing
and prepared-semantics APIs execute the fifteen remaining native ARM32 handlers:
ADR, LDM/STM/STMIB/PUSH/POP, TBB/TBH, PKHBT/PKHTB,
SMLABB/SMLABT/SMLATB/SMLATT and UMAAL. ARM/Thumb caller programs save/restore
symbolic registers, compute signed packed products, copy register sets, return
through a loaded PC and execute byte/halfword table-selected target blocks.

Preserve native false-PUSH address stores, live stack/base observations,
multi-load PC/interworking behavior, packed AST widths, accumulator-taint
omissions and UMAAL's two separate destination addends. Reuse the shared paired
multiply path and existing engines. Add one verification adapter; no production
crate/dependency, unsafe code or public entry point is added.'''
    limits = '''The corpus covers 96 input programs, 5,672 structured requests and 211 generated
invalid requests, six public routes, eight mode combinations and thirteen hook
configurations. Ten complete callers finish on all six routes. The initial
5,019 cases and 84 programs remain unchanged; a native-only supplement appends
864 cases and twelve complete-return/table/IT/overlap/unaligned-PC programs.

Native-only probes identify access violations for optimized overlapping SMLA
forms when an AST collapses to a reference without children. Those combinations
are outside this finite corpus; overlapping forms in other modes and optimized
nonoverlapping forms remain covered. Rust reports malformed operands safely;
no native-crash equivalence or all-encoding/hardware conformance is claimed.
The initial failed DLL-runtime recording is retained separately as a failed
setup artifact. Initial native ground truth was repeated and sealed before
production wiring, with the supplemental corpus recorded separately.

All historical sources, recordings, bindings and receipts retain entry bytes
or exact shared-file before-images; reproducible Cargo caches are excluded.
No tolerance, known difference, source activation or historical gate waiver.'''
    remaining = '''AArch64 has Rust routes for all 175 native-dispatched instruction IDs and
ARM32/Thumb for all 92, subject to the finite recorded-form boundaries and
explicit native source/decoder limits. This completes native ARM instruction
handler routing, not the whole library. Solver/LLVM integration, lifecycle
aliases and release-target decisions retain their existing boundaries.
No capability is currently claimed; continue with one coherent capability
under ADR-112 after the next user continuation.'''
    checkpoint = f'''# F4k: ARM32 stack, table dispatch and DSP programs complete

Complete under ADR-126 and `codex-f4k-2026-11-25`.

{capability}

{evidence}

[Validation](../arm32-completion-integration/validation.json) |
[Gate](../arm32-completion-integration/gate.json) |
[Coverage](../arm32-completion-integration/coverage.json) |
[Native models](../arm32-completion-integration/native-contracts.json) |
[ARM32 dispatch](../arm32-completion-integration/arm32-dispatch-inventory.json) |
[Retained replay](../arm32-completion-integration/retained.json) |
[Final Rust replay](../arm32-completion-integration/final-rust-replay.json) |
[Preservation](../arm32-completion-integration/preservation.json) |
[Measured map](../arm32-completion-integration/PORT_MAP.md) |
[Stack contracts](../research/arm32-completion-stack-contracts.md) |
[DSP contracts and native crash boundary](../research/arm32-completion-dsp-contracts.md) |
[Public Rust tests](../arm-context-core/tests/arm32_completion.rs).

{limits}

Reproduce using the retained CPython 3.14.6 runtime:

```powershell
$completionPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
& $completionPython rust/arm32-completion-fixtures/native_contracts.py
& $completionPython rust/arm32-completion-fixtures/coverage.py
& $completionPython rust/arm32-completion-fixtures/dispatch_inventory.py
& $completionPython rust/arm32-completion-unit/verify.py
```

The verifier supports `--phase`; replay requires no assembler.

{remaining}
'''
    target = ROOT / "rust/arm32-completion-unit/CHECKPOINT.md"
    assert not target.exists(), "The completion checkpoint was already published."
    target.write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    old = path.read_text(encoding="utf-8").removeprefix("# Handoff\n\n").replace("## Active handoff:", "## Previous handoff:", 1)
    path.write_text("# Handoff\n\n## Active handoff: F4k complete (ADR-126, 2026-11-25)\n\n"
        "[Checkpoint](arm32-completion-unit/CHECKPOINT.md) | [Validation](arm32-completion-integration/validation.json).\n\n"
        + evidence + "\n\n" + remaining + "\n\n" + old, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    source = path.read_text(encoding="utf-8").replace("Claimed by `codex-f4k-2026-11-25`", "Done, ADR-126; `codex-f4k-2026-11-25`", 1)
    source = source.replace("ADR-125 is the latest completed implementation checkpoint.",
        "ADR-126 is the latest completed implementation checkpoint.\n\n" + evidence
        + "\n\n[Current checkpoint](arm32-completion-unit/CHECKPOINT.md).\n\n" + remaining + "\n\nThe following ADR-125 results are historical.", 1)
    source = source.replace("| F4 remaining ARM execution coverage | ARM32 packet memory delivered | 15 native ARM32 handlers remain; use the measured dispatch inventory. |",
        "| Native ARM execution routing | Complete, ADR-126 | 175/175 AArch64 and 92/92 ARM32 IDs; retain finite-form and native source limits. |", 1)
    path.write_text(source, encoding="utf-8")
    with (ROOT / "rust/DECISIONS.md").open("a", encoding="utf-8") as stream:
        stream.write("\n## ADR-126: Deliver remaining native ARM32 stack, table dispatch and DSP programs\n\n"
            "Status: accepted and implemented (2026-11-25).\n\n"
            "Context: The user requested continued rust-anything migration without overly fine units. ADR-112 applies.\n\nDecision: "
            + capability + "\n\n" + evidence + "\n\n" + limits + "\n\nConsequences: " + remaining + "\n")
    for name in ("delivery-plan.md", "semantics-plan.md"):
        path = ROOT / "rust" / name
        source = path.read_text(encoding="utf-8")
        if name == "delivery-plan.md":
            source = source.replace("Current state (2026-11-25): F4i delivers", "Historical ADR-124 state: F4i delivers", 1)
        update = "\nCurrent checkpoint: F4k completes remaining native ARM32 routing under ADR-126; "
        update += "all 92 ARM32 and 175 AArch64 native IDs have Rust routes. Finite forms and native limits remain; "
        update += "see [checkpoint](arm32-completion-unit/CHECKPOINT.md). Whole-library migration remains open.\n"
        first_line, rest = source.split("\n", 1)
        path.write_text(first_line + "\n" + update + rest, encoding="utf-8")
    with (ROOT / "rust/GLOSSARY.md").open("a", encoding="utf-8") as stream:
        stream.write("\n- **ARM32 completion capability (ADR-126)**: stack/multi-register transfers, table dispatch and packed DSP through `execution_arm32_completion`; UMAAL shares the existing paired-multiply engine.\n"
            "- **Native instruction routing coverage**: a Rust route for each handler in the pinned native switch; distinct from all-encoding, arbitrary-prepared-operand or hardware conformance.\n")
    print(evidence)


if __name__ == "__main__":
    main()
