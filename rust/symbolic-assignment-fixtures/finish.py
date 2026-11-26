"""Publish the symbolic assignment checkpoint only after all milestone evidence passes."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/symbolic-assignment-integration"
UNIT = ROOT / "rust/symbolic-assignment-unit"


def main():
    """Update the active plan, handoff, ADR and glossary from measured validation receipts."""
    validation = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert validation["passed"]
    count = validation["cases"]
    retained, final = validation["retained"], validation["final_replay"]
    tests = validation["workspace"]["tests"]["passed_tests"]
    checks = validation["coverage"]["independent_checks"]
    gates = len(validation["affected_gates"])
    bench = next(row for row in validation["bench"] if row["fn"] == "complete")
    summary = f"""Context manual symbolic state assignment and ARM consumers are complete under
ADR-131 and `codex-symbolic-assignment-2026-11-26`. Owner/scoped APIs assign a
retained expression to a parent register or memory and inspect symbolic byte
membership. The binding-free ARM example injects input + 5 into both locations,
then executes a load/add/store program: input 37 produces 84.

All {count:,} new native cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All {retained['adapters']} retained native/Rust corpora freshly match
{retained['cases']:,} cases. The unchanged final build matches {final['cases']:,} cases across
{final['adapters']} adapters, bound to source, recording and DLL hashes before and after
replay. All {gates} affected gates, workspace fmt/check, warnings-denied Clippy,
{tests:,} tests and debug/release builds pass. Fourteen public tests include
84 independent ARM integer workloads; the native audit adds {checks:,} independent
integer/membership checks.

Complete fixture timing is {bench['original_ns']/1000:.3f} us native versus
{bench['rust_ns']/1000:.3f} us Rust ({bench['speedup']:.2f}x), including setup, assignments,
execution, snapshots, JSON and the bridge. This is not isolated API or application speed.

Memory assignment retains descending byte publication, live source-root
replacement, branch-selected array publication, raw physical synchronization,
native errors and partial state on callback failure. Immutable registers receive
metadata changes without a physical write. Assignment does not propagate taint.
The initial binding-error corpus remains an exact byte prefix; the complete
observer supplements it. Both native recordings were repeated twice.
An additional 219 independently recorded cases include eight exact native
SET-callback lifetime checks; every recording was repeated twice.

Production reuses the existing engines and contains neither Python nor the
original Triton implementation in its dependency closure. No new production
dependency, tolerance, known difference, source activation or historical gate
waiver is introduced. Whole-library migration remains incomplete. Existing
instruction-form, lifecycle/alias, solver/LLVM, DOT and release-target boundaries
remain. The capability claim is complete; no capability is currently claimed.
Keep subsequent work capability-sized under ADR-112.
"""
    checkpoint = "# Context manual symbolic state assignment and ARM consumers\n\n" + summary + """
Implementation: `arm-context-core/src/symbolic_assignment.rs` supplies four owner
APIs and four scoped delegates. Parent-register installation reuses the registry
and raw SET path; memory uses the callback-aware expression allocator and raw
physical writer. The shared registry's new installation seam captures the array
branch chosen before callbacks; the existing installation entry retains its
prior behavior. No CPU/registry/expression borrow spans a user callback.

Native finite coverage includes ARM32, Thumb and AArch64; scalar, aligned,
array and aligned/ONLY_ON_SYMBOLIZED settings; three values; six normal,
constant, alias, width-error and wrapping actions; eight callback settings;
owner/scoped entry. It captures live-root replacement, both mode-toggle
directions, failed AST allocation and register/memory writes, partial byte
publication and retained IDs. Public tests add immutable xzr, retry suppression,
captured physical SET values, wrapping membership and array-history semantics.
This does not prove arbitrary instruction forms or malformed native metadata.

The initial observer called an unavailable Python origin accessor. Its 3,671
expected results are preserved. A separate complete observer uses the actual
public origin accessor and a small C++ raw-range query omitted by the Python
binding. Its 3,671 cases supplement the initial corpus without changing any
expected byte. The verification transport also preserves the pinned Python
callback binding's retained returned AST owners; production ownership is unchanged.
The final 219-case lifetime observer establishes old SSA dependency expiry
inside SET callbacks, including folding and register/memory variants, without
retaining a Rust root-lookup temporary through the physical callback.

Historical map staging used hardlinks to production source. Production was
detached and the historical links restored from exact entry bytes before
validation. The preservation receipt checks historical recordings, generated
bindings, source pins and receipts; no historical receipt is resealed to claim
it validates the new work. Replay workers resume only when the full source,
recording and binary pin is unchanged, and the final pin is checked again.

[Plan](../symbolic-assignment-plan.md) |
[Primary contracts](../research/symbolic-assignment-contracts.md) |
[Validation](../symbolic-assignment-integration/validation.json) |
[Diff](../symbolic-assignment-integration/diff.json) |
[Gate](../symbolic-assignment-integration/gate.json) |
[Coverage](../symbolic-assignment-integration/coverage.json) |
[Retained regression](../symbolic-assignment-integration/retained.json) |
[Final replay](../symbolic-assignment-integration/final-rust-replay.json) |
[Affected gates](../symbolic-assignment-integration/affected-gates.json) |
[Shadows](../symbolic-assignment-integration/shadows.json) |
[Preservation](../symbolic-assignment-integration/preservation.json) |
[Measured map](../symbolic-assignment-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/symbolic_assignment.rs) |
[Public example](../arm-context-core/examples/symbolic_assignment.rs).

Run the binding-free example:

```powershell
cargo run -p ferriton-arm-context-core --example symbolic_assignment --locked --offline
```

Reproduce the milestone with the retained runtime:

```powershell
$assignmentPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
& $assignmentPython rust/symbolic-assignment-unit/verify.py
```

Use `--phase replays` to resume an interrupted native/Rust corpus run. Changes
to source, recordings or DLLs invalidate prior per-adapter receipts.
"""
    (UNIT / "CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("## Current claim:"), text.index("## Previous checkpoint:")
    text = text[:start] + "## Current checkpoint: Context symbolic assignment (ADR-131)\n\n" + summary + "\n[Checkpoint](symbolic-assignment-unit/CHECKPOINT.md) |\n[Validation](symbolic-assignment-integration/validation.json).\n\n" + text[end:]
    text = text.replace("| Context taint inspection and propagation |", "| Context manual symbolic state assignment | Done, ADR-131; `codex-symbolic-assignment-2026-11-26` | [Capability and validation](symbolic-assignment-unit/CHECKPOINT.md). |\n| Context taint inspection and propagation |", 1)
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    text = path.read_text(encoding="utf-8-sig").replace("## Active handoff:", "## Previous handoff:", 1)
    text = text.replace("# Handoff\n", "# Handoff\n\n## Active handoff: Context symbolic assignment complete (ADR-131, 2026-11-26)\n\nLoad rust-anything and [delivery-plan.md](delivery-plan.md).\n[Checkpoint](symbolic-assignment-unit/CHECKPOINT.md) | [Validation](symbolic-assignment-integration/validation.json).\n\n" + summary, 1)
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/DECISIONS.md"
    text = path.read_text(encoding="utf-8-sig")
    start = text.index("## ADR-131:")
    adr = text[start:].replace("Status: implementation in progress", "Status: complete", 1)
    adr = adr[:adr.index("Consequences:")] + summary + "\nConsequences: The capability claim is complete. Subsequent work retains ADR-112\nand existing scope/compatibility decisions.\n"
    text = text[:start] + adr
    text = text.replace("Latest completed capability: [Context taint / ADR-130](context-taint-unit/CHECKPOINT.md).", "Latest completed capability: [Context symbolic assignment / ADR-131](symbolic-assignment-unit/CHECKPOINT.md).")
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/delivery-plan.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("Current checkpoint:"), text.index("Active workflow:")
    text = text[:start] + "Current checkpoint: Context manual symbolic state assignment and ARM consumers\nare complete under ADR-131. [Checkpoint](symbolic-assignment-unit/CHECKPOINT.md)\nand [validation](symbolic-assignment-integration/validation.json) contain current\nresults. Whole-library migration remains open; retain capability-sized delivery.\n\n" + text[end:]
    path.write_text(text, encoding="utf-8")
    with (ROOT / "rust/GLOSSARY.md").open("a", encoding="utf-8") as stream:
        stream.write("\n## Context symbolic assignment (ADR-131)\n\n- **Manual assignment**: `assign_register_expression` and `assign_memory_expression`\n  inject a retained AST expression without creating instruction metadata.\n- **Branch-selected array publication**: the memory assignment branch captured\n  before callbacks determines the byte's array-root update, even if modes change.\n- **Symbolic byte membership**: `is_memory_symbolized` and\n  `is_memory_range_symbolized` inspect byte-owner ASTs without concrete reads.\n- **Live assignment root**: later extracts and final memory SET read the source\n  expression's current AST after earlier allocation callbacks may replace it.\n")
    path = ROOT / "rust/symbolic-assignment-plan.md"
    text = path.read_text(encoding="utf-8")
    path.write_text(text.replace("Claimed by", "Complete under ADR-131; implemented by", 1), encoding="utf-8")
    print(summary, flush=True)


if __name__ == "__main__":
    main()
