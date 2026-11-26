"""Publish the concrete-state capability only after its complete milestone is validated."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/concrete-state-integration"
UNIT = ROOT / "rust/concrete-state-unit"


def main():
    """Update the map, ADR, handoff and glossary from measured evidence."""
    validation = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert validation["passed"]
    count = validation["cases"]
    retained, final = validation["retained"], validation["final-rust-replay"]
    tests = validation["workspace"]["tests"]["passed_tests"]
    checks = validation["coverage"]["independent_checks"]
    gates = len(validation["affected-gates"])
    bench = next(row for row in validation["bench"] if row["fn"] == "complete")
    summary = f"""Concrete-state transplant and ARM consumers are complete under ADR-132 and
`codex-concrete-state-2026-11-26`. Owner/scoped APIs copy physical registers,
sparse memory and exclusive tags, clear destination symbolic bindings and run
ARM32/Thumb/AArch64 consumers. The binding-free example imports register 37
and memory 5, then executes a load/add/store program producing 42.

All {count:,} new native cases match, gate passes 12/12 and four shadow modes
have zero mismatches. All {retained['adapters']} retained native/Rust corpora freshly match
{retained['cases']:,} cases. The unchanged final build matches {final['cases']:,} cases across
{final['adapters']} adapters, bound to source, recording and DLL hashes before/after
replay. All {gates} affected gates, workspace fmt/check, warnings-denied Clippy,
{tests:,} tests and debug/release builds pass. Twelve public tests include 18
independent ARM integer workloads; native snapshots add {checks:,} independent checks.

Complete fixture timing is {bench['original_ns']/1000:.3f} us native versus
{bench['rust_ns']/1000:.3f} us Rust ({bench['speedup']:.2f}x), including setup, symbolic
state, transplant, execution, observations, JSON and bridge. This does not
establish isolated API or application speed.

Assignment retains target Thumb/IT decoder state, modes, variables, paths,
taint and symbolic callbacks. Concrete accesses follow the callback object
captured from the source CPU, including chained copies, late registration,
donor changes and suppression on callback failure. Physical state is independent.
The safe Rust API retains its donor with Rc and reports conflicting borrows.
Pending register reads retain a physical snapshot if their CPU is replaced;
the finite recorded observations match, without a general guarantee for native
callbacks that destroy a suspended CPU or arbitrary lifecycle aliases.

The initial missing Python-method corpus remains an exact byte prefix; the
complete observer supplements it. Both native recordings were repeated twice.
Callback fixtures were separated from exported observers and both corpora were
rerecorded natively with every expected byte unchanged. Earlier artifacts,
source pins, generated bindings and receipts remain intact. No new production
dependency, tolerance, known difference, activation or historical gate waiver.

Whole-library migration remains incomplete. Existing instruction-form,
lifecycle/alias, solver/LLVM, DOT and release-target boundaries remain. This
capability claim is complete; no capability is currently claimed. Continue
with one coherent capability under ADR-112.
"""
    checkpoint = "# Concrete-state transplant and ARM consumers\n\n" + summary + """
Implementation: `arm-context-core/src/concrete_state.rs` provides owning/scoped
state transplant, sparse physical memory and exclusive-tag APIs. CPU copy-into
methods preserve local decoder state; existing snapshot semantics are unchanged.
Concrete dispatch selects the captured callback object directly instead of
following that Context's later CPU routing. Block simplification uses the same
captured origin. Architecture replacement resets concrete callback provenance;
reset and clear retain native callback-pointer behavior.

Finite native coverage: three ARM execution modes, three target memory modes,
three input values, five hook settings, four copy/replacement actions and owning
or scoped entry, plus mismatch/unconfigured and transport cases. Public tests
also cover vectors/system registers, active IT state, wrapping zeros/tags,
retained AST/variables/path/taint, safe donor lifetime, callback-owner cycles,
block simplification and suspended read replacement. This is not all-encoding,
hardware or arbitrary native alias conformance.

The native Python binding omits `setConcreteState`, sparse physical memory and
exclusive-tag methods; the new C++ observer forwards to the pinned implementation.
The initial observer reached a missing path-count Python method inside its
snapshot. Its results are preserved; a second complete observer uses the public
path-vector length. Extracting caught callback failures into a separate fixture
module avoids attributing their exceptions to the public observer; both original
recordings were independently recreated with identical bytes and provenance.

Production sources were detached from historical staging hardlinks before edits.
All historic artifacts are checked against entry hashes or saved before-images.
No earlier receipt is overwritten to claim it proves this capability. Native
and Rust replay workers bind every resumable receipt to a complete source,
recording and DLL fingerprint and check that fingerprint after the full run.

[Plan](../concrete-state-plan.md) |
[Contracts](../research/concrete-state-transplant-contracts.md) |
[Validation](../concrete-state-integration/validation.json) |
[Gate](../concrete-state-integration/gate.json) |
[Diff](../concrete-state-integration/diff.json) |
[Coverage](../concrete-state-integration/coverage.json) |
[Final replay](../concrete-state-integration/final-rust-replay.json) |
[Affected gates](../concrete-state-integration/affected-gates.json) |
[Shadows](../concrete-state-integration/shadows.json) |
[Preservation](../concrete-state-integration/preservation.json) |
[Measured map](../concrete-state-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/concrete_state.rs).

Run the binding-free example:

```powershell
cargo run -p ferriton-arm-context-core --example concrete_state --locked --offline
```

Reproduce the integration milestone:

```powershell
$statePython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
$env:PYTHONUTF8 = '1'
& $statePython rust/concrete-state-unit/verify.py
```

Use `--phase replays` to resume source-bound native/Rust corpus checks. Any
source, recording or DLL change invalidates earlier per-unit replay receipts.
"""
    (UNIT / "CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8-sig")
    start,end = text.index("## Current claim:"), text.index("## Previous checkpoint:")
    text = text[:start] + "## Current checkpoint: Concrete-state transplant (ADR-132)\n\n" + summary + "\n[Checkpoint](concrete-state-unit/CHECKPOINT.md) |\n[Validation](concrete-state-integration/validation.json).\n\n" + text[end:]
    text = text.replace("| Context manual symbolic state assignment |", "| Concrete-state transplant and ARM consumers | Done, ADR-132; `codex-concrete-state-2026-11-26` | [Capability and validation](concrete-state-unit/CHECKPOINT.md). |\n| Context manual symbolic state assignment |",1)
    path.write_text(text,encoding="utf-8")
    path=ROOT / "rust/HANDOFF.md"
    text=path.read_text(encoding="utf-8-sig").replace("## Active handoff:","## Previous handoff:",1)
    text=text.replace("# Handoff\n","# Handoff\n\n## Active handoff: Concrete-state transplant complete (ADR-132, 2026-11-26)\n\nLoad rust-anything and [delivery-plan.md](delivery-plan.md).\n[Checkpoint](concrete-state-unit/CHECKPOINT.md) | [Validation](concrete-state-integration/validation.json).\n\n"+summary,1)
    path.write_text(text,encoding="utf-8")
    path=ROOT / "rust/DECISIONS.md"
    text=path.read_text(encoding="utf-8-sig")
    start=text.index("## ADR-132:")
    adr=text[start:].replace("Status: implementation in progress","Status: complete",1)
    adr=adr[:adr.index("Consequences:")]+summary+"\nConsequences: The capability claim is complete; ADR-112 and existing compatibility/scope decisions remain.\n"
    text=text[:start]+adr
    text=text.replace("Latest completed capability: [Context symbolic assignment / ADR-131](symbolic-assignment-unit/CHECKPOINT.md).","Latest completed capability: [Concrete-state transplant / ADR-132](concrete-state-unit/CHECKPOINT.md).")
    path.write_text(text,encoding="utf-8")
    path=ROOT / "rust/delivery-plan.md"
    text=path.read_text(encoding="utf-8-sig")
    start,end=text.index("Current checkpoint:"),text.index("Active workflow:")
    text=text[:start]+"Current checkpoint: Concrete-state transplant and ARM consumers are complete\nunder ADR-132. [Checkpoint](concrete-state-unit/CHECKPOINT.md) and\n[validation](concrete-state-integration/validation.json) contain current results.\nWhole-library migration remains open; retain capability-sized delivery.\n\n"+text[end:]
    path.write_text(text,encoding="utf-8")
    with (ROOT / "rust/GLOSSARY.md").open("a",encoding="utf-8") as stream:
        stream.write("\n## Concrete-state transplant (ADR-132)\n\n- **Concrete transplant**: `set_concrete_state` copies CPU storage/tags then clears\n  target symbolic bindings, retaining target analysis and decoder state.\n- **Captured callback object**: the source CPU's concrete callback owner at copy\n  time; later copies into that Context do not redirect earlier destinations.\n- **Sparse physical memory**: `concrete_memory` includes defined zero-valued bytes\n  and excludes missing bytes; iteration order is independent of native hash order.\n- **Retired register-read CPU**: a physical snapshot retained if callbacks replace\n  the CPU of an active register read; a safe Rust lifetime boundary.\n")
    path=ROOT / "rust/concrete-state-plan.md"
    text=path.read_text(encoding="utf-8")
    path.write_text(text.replace("Claimed by","Complete under ADR-132; implemented by",1),encoding="utf-8")
    print(summary,flush=True)


if __name__ == "__main__":
    main()
