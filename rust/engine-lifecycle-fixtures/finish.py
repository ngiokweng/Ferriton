"""Publish the lifecycle checkpoint only after its complete source-bound milestone passes."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/engine-lifecycle-integration"
UNIT = ROOT / "rust/engine-lifecycle-unit"


def main():
    """Update the current plan, handoff and decision using measured verification results."""
    validation = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert validation["passed"]
    for fingerprints in [validation["source_sha256"]] + [validation["final-rust-replay"][field] for field in ("source_sha256", "artifact_sha256", "recording_sha256")]:
        for name, wanted in fingerprints.items():
            assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted, name
    final, retained, bench = validation["final-rust-replay"], validation["retained"], validation["bench"][0]
    assert validation["gate"]["passed"] and all(row["passed"] for row in validation["workspace"].values())
    summary = f"""Context engine lifecycle and reusable analysis sessions are complete under ADR-134
and `codex-engine-lifecycle-2026-11-26`. Owner/scoped APIs remove and reinitialize
analysis engines independently of the selected CPU, control AST representation
and reset reusable sessions. The binding-free example runs two fresh symbolic
analyses on AArch64, ARM and Thumb, preserving input 37 and producing 42 each time.

All {validation['cases']:,} new native cases match; gate passes 12/12 and four shadow
modes have zero mismatches. All {retained['adapters']} retained native/Rust corpora freshly
match {retained['cases']:,} cases. The same final build matches {final['cases']:,} cases
across {final['adapters']} adapters, with source, recording and DLL hashes checked before
and after replay. All {len(validation['affected-gates'])} affected gates, workspace fmt/check,
warnings-denied Clippy, {validation['workspace']['tests']['passed_tests']:,} tests and debug/release
builds pass. Eleven public lifecycle tests include nine independently checked
execution iterations; native corpus checks add {validation['coverage']['independent_checks']:,}
arithmetic and lifecycle assertions. A separate repeated native supplement
checks displaced engine ownership, variable-width collisions, LEA suppression,
unconfigured guards and active Thumb IT state.

The complete fixture measures {bench['original_ns']/1000:.3f} us native versus
{bench['rust_ns']/1000:.3f} us Rust ({bench['speedup']:.2f}x), including setup, retained
graphs, rendering/lifting, callbacks, repeated analysis, observations, JSON and
the bridge. This is not an isolated API or application speed measurement.

Removing engines retains physical CPU state, Thumb decoder state, modes and
callbacks while replacing AST context. Physical writes and concrete-state
transplants commit before the missing-symbolic-engine error. Empty area writes
remain successful. Direct initialization retains the current AST and displaced
engine-owned graphs, restarting IDs with native variable-pool collisions.
Displaced Rust owners are retained until the Context drops; native leaked-owner
lifetime after Context destruction is outside the existing alias boundary.
Four unconfigured symbolic facade guards now preserve native NO_SYMBOLIC errors.

Prior artifacts, recordings, generated bindings and native source pins match
their preserved seals. During integration, one historical corpus record failed
its seal and native replay. Its anomalous bytes were archived; three independent
backups agreed byte for byte with the original seal. The shared file and its
hardlink aliases were restored from those exact bytes, with the cause still
undetermined. Preservation and native/Rust replay then passed without changing
expected behavior or verification criteria. See the integrity-repair receipt.
No production dependency, tolerance, known difference, source activation
or historical gate waiver is added. Whole-library migration remains incomplete:
instruction-form coverage, arbitrary active lifecycle/destructor aliases,
solver/LLVM inclusion, DOT equivalence and release targets retain their existing
boundaries. Native processing after engine removal dereferences null IR; this
undefined path is excluded from parity, and Rust returns its existing IR error.
This capability claim is complete; no capability is currently claimed.
Continue with one coherent capability under ADR-112.
"""
    checkpoint = "# Context engine lifecycle and reusable analysis sessions\n\n" + summary + """
Implementation: [engine_lifecycle.rs](../arm-context-core/src/engine_lifecycle.rs)
and the shared Context facade separate selected CPU ownership from live engines.
Metadata, concrete access, disassembly and concrete-state transplant use either
the live or detached CPU. Analysis guards continue to require actual engines.
No production Python bindings or original-runtime dependency is introduced.
The existing callback-free registry helpers retain their historical Rust-only
unconfigured architecture guard; native-equivalent symbolic facade calls use
the symbolic guard. Native lifecycle methods omitted by Python are observed by
a separately built C++ extension calling the pinned public implementation.

The finite corpus covers all 1,728 declared combinations: unconfigured,
AArch64, ARM and Thumb, six lifecycle transactions, four initial representation
values (including the native invalid-mode error), three physical inputs, direct
or callback entry and three memory modes, plus generated invalid requests.
Reset runs directly where deleting active native callback state is outside the
established alias boundary. Each native recording was repeated twice before
the Rust implementation. The initial Python missing-clear-method recording is
retained as bootstrap evidence; the complete observer replaced that method
before rerecording and sealing the authoritative corpus. Expected outputs were
never manually edited. No new enum-invalid, OOM, null-IR crash or full destructor
lifetime equivalence is claimed.

[Plan](../engine-lifecycle-plan.md) |
[Contracts](../research/engine-lifecycle-contracts.md) |
[Validation](../engine-lifecycle-integration/validation.json) |
[Gate](../engine-lifecycle-integration/gate.json) |
[Diff](../engine-lifecycle-integration/diff.json) |
[Coverage](../engine-lifecycle-integration/coverage.json) |
[Native supplement](../engine-lifecycle-integration/native-supplement.json) |
[Final replay](../engine-lifecycle-integration/final-rust-replay.json) |
[Affected gates](../engine-lifecycle-integration/affected-gates.json) |
[Shadows](../engine-lifecycle-integration/shadows.json) |
[Preservation](../engine-lifecycle-integration/preservation.json) |
[Integrity repair](../engine-lifecycle-integration/integrity-repair.json) |
[Measured map](../engine-lifecycle-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/engine_lifecycle.rs).

Run the binding-free caller:

```powershell
cargo run -p ferriton-arm-context-core --example reusable_sessions --locked --offline
```

Reproduce the milestone:

```powershell
$lifecyclePython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
$env:PYTHONUTF8 = '1'
& $lifecyclePython rust/engine-lifecycle-unit/verify.py
```

Use `--phase replays` to resume source-bound corpus workers. Source, recording
or DLL changes invalidate their earlier receipts. Historical verification
scripts and receipts remain unchanged.
"""
    (UNIT / "CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("## Current claim:"), text.index("## Previous checkpoint:")
    text = text[:start] + "## Current checkpoint: Context engine lifecycle (ADR-134)\n\n" + summary + "\n[Checkpoint](engine-lifecycle-unit/CHECKPOINT.md) |\n[Validation](engine-lifecycle-integration/validation.json).\n\n" + text[end:]
    text = text.replace("| ARM architecture inspection and patch preparation |", "| Context engine lifecycle and reusable analysis sessions | Done, ADR-134; `codex-engine-lifecycle-2026-11-26` | [Capability and validation](engine-lifecycle-unit/CHECKPOINT.md). |\n| ARM architecture inspection and patch preparation |", 1)
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    text = path.read_text(encoding="utf-8-sig").replace("## Active handoff:", "## Previous handoff:", 1)
    path.write_text(text.replace("# Handoff\n", "# Handoff\n\n## Active handoff: Context engine lifecycle complete (ADR-134, 2026-11-26)\n\nLoad rust-anything and [delivery-plan.md](delivery-plan.md).\n[Checkpoint](engine-lifecycle-unit/CHECKPOINT.md) | [Validation](engine-lifecycle-integration/validation.json).\n\n" + summary, 1), encoding="utf-8")
    path = ROOT / "rust/DECISIONS.md"
    text = path.read_text(encoding="utf-8-sig")
    start = text.index("## ADR-134:")
    adr = text[start:].replace("Status: implementation in progress", "Status: complete", 1)
    adr = adr[:adr.index("Consequences:")] + summary + "\nConsequences: This capability is complete; ADR-112 and the existing compatibility/scope decisions remain.\n"
    text = text[:start] + adr
    text = text.replace("Latest completed capability: [ARM architecture inspection / ADR-133](architecture-info-unit/CHECKPOINT.md).", "Latest completed capability: [Context engine lifecycle / ADR-134](engine-lifecycle-unit/CHECKPOINT.md).")
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/delivery-plan.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("Current checkpoint:"), text.index("Active workflow:")
    path.write_text(text[:start] + "Current checkpoint: Context engine lifecycle and reusable analysis sessions are\ncomplete under ADR-134. [Checkpoint](engine-lifecycle-unit/CHECKPOINT.md) and\n[validation](engine-lifecycle-integration/validation.json) contain current results.\nWhole-library migration remains open; retain capability-sized delivery.\n\n" + text[end:], encoding="utf-8")
    with (ROOT / "rust/GLOSSARY.md").open("a", encoding="utf-8") as stream:
        stream.write("\n## Reusable analysis sessions (ADR-134)\n\n- **Detached CPU**: a selected, physically intact ARM CPU after analysis engines\n  are removed; metadata, reads and disassembly remain available.\n- **Engine removal**: destruction of active analysis state and replacement of AST\n  context, retaining CPU, modes, callbacks and decoder state.\n- **Direct initialization**: fresh engines over the same CPU and AST context,\n  restarting IDs while retaining displaced graph owners and native collisions.\n- **Session reset**: engine removal/recreation followed by physical-state,\n  callback and mode clearing; an unconfigured owner remains unchanged.\n")
    path = ROOT / "rust/engine-lifecycle-plan.md"
    text = path.read_text(encoding="utf-8")
    path.write_text(text.replace("Claimed by", "Complete under ADR-134; implemented by", 1), encoding="utf-8")
    shutil.copyfile(AUDIT / "PORT_MAP.md", ROOT / "rust/PORT_MAP.md")
    print(summary, flush=True)


if __name__ == "__main__": main()
