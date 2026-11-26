"""Publish the explicit callback checkpoint only from complete source-bound evidence."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/explicit-callback-integration"
UNIT = ROOT / "rust/explicit-callback-unit"


def main():
    """Update the claim and handoff after the capability's integration milestone passes."""
    validation = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert validation["passed"]
    fingerprints = [validation["source_sha256"]]
    fingerprints += [validation["final-rust-replay"][field] for field in ("source_sha256", "artifact_sha256", "recording_sha256")]
    for group in fingerprints:
        for name, wanted in group.items():
            assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted, name
    final, retained = validation["final-rust-replay"], validation["retained"]
    assert validation["gate"]["passed"] and all(row["passed"] for row in validation["workspace"].values())
    assert all(row["passed"] for row in validation["affected-gates"].values())
    assert validation["coverage"]["passed"]
    bench = validation["bench"][0]
    coverage = validation["coverage"]
    summary = f"""Explicit concrete callbacks and lazy ARM inputs are complete under ADR-136
and `codex-explicit-callback-2026-11-26`. Owner/scoped Context APIs dispatch
memory and register GET events directly, allowing external trace and emulator
callers to populate inputs before execution. The binding-free example loads
input 37 and memory 5 on AArch64, ARM and Thumb and produces 42.

All {validation['cases']:,} new native cases match; gate passes 12/12 and four
shadow modes have zero mismatches. All {retained['adapters']} retained native/Rust
corpora freshly match {retained['cases']:,} cases. The same final build matches
{final['cases']:,} cases across {final['adapters']} adapters, with source,
recording and DLL hashes checked before and after replay. All
{len(validation['affected-gates'])} affected gates, workspace fmt/check,
warnings-denied Clippy, {validation['workspace']['tests']['passed_tests']:,}
tests and debug/release builds pass. {coverage['public_tests']} public tests
and three public execution workloads exercise the usable entry points;
{coverage['native_execution_workloads']} native program observations and
{coverage['independent_checks']:,} independent guard/state/arithmetic checks
validate the characterization domain.

Complete-fixture timing is {bench['original_ns']/1000:.3f} us native versus
{bench['rust_ns']/1000:.3f} us Rust ({bench['speedup']:.2f}x), including setup,
callback dispatch, observations, JSON and the bridge. This does not measure
isolated APIs or application performance.

Explicit events use the Context's own callbacks, independently of a copied
CPU's donor callback routing. They do not perform a physical read or require
an architecture. Native global-defined guards, overload errors, memory LEA
refresh, reentry and sticky failure suppression retain their native behavior.

Earlier recordings, generated bindings, receipts and native source pins remain
intact. No production dependency, tolerance, known difference, source activation
or historical gate waiver is introduced. Whole-library migration remains
incomplete; existing instruction-form, lifecycle/alias, solver/LLVM,
DOT-equivalence and release-target boundaries remain. This capability claim
is complete; no capability is currently claimed. Continue with one coherent
capability under ADR-112.
"""
    checkpoint = "# Explicit concrete callbacks and lazy inputs checkpoint\n\n" + summary + """

[Plan](../explicit-callback-plan.md) |
[Native contracts](../research/explicit-callback-contracts.md) |
[Validation](../explicit-callback-integration/validation.json) |
[Gate](../explicit-callback-integration/gate.json) |
[Diff](../explicit-callback-integration/diff.json) |
[Coverage](../explicit-callback-integration/coverage.json) |
[Final replay](../explicit-callback-integration/final-rust-replay.json) |
[Affected gates](../explicit-callback-integration/affected-gates.json) |
[Shadows](../explicit-callback-integration/shadows.json) |
[Preservation](../explicit-callback-integration/preservation.json) |
[Measured map](../explicit-callback-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/explicit_callbacks.rs).

Run the standalone Rust caller:

```powershell
cargo run -p ferriton-arm-context-core --example lazy_inputs --locked --offline
```

Reproduce the integration milestone:

```powershell
$callbackPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
$env:PYTHONUTF8 = '1'
& $callbackPython rust/explicit-callback-unit/verify.py
```

Use `--phase replays` to resume source-bound workers; changed source, recording
or DLL bytes invalidate prior receipts. Historical verifiers remain unchanged.
"""
    (UNIT / "CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("## Current claim:"), text.index("## Previous checkpoint:")
    text = text[:start] + "## Current checkpoint: Explicit concrete callbacks (ADR-136)\n\n" + summary + "\n[Checkpoint](explicit-callback-unit/CHECKPOINT.md) |\n[Validation](explicit-callback-integration/validation.json).\n\n" + text[end:]
    anchor = "| Sparse memory images and range invalidation |"
    text = text.replace(anchor, "| Explicit concrete callbacks and lazy inputs | Done, ADR-136; `codex-explicit-callback-2026-11-26` | [Capability and validation](explicit-callback-unit/CHECKPOINT.md). |\n" + anchor, 1)
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    text = path.read_text(encoding="utf-8-sig").replace("## Active handoff:", "## Previous handoff:", 1)
    path.write_text(text.replace("# Handoff\n", "# Handoff\n\n## Active handoff: Explicit concrete callbacks complete (ADR-136, 2026-11-26)\n\nLoad rust-anything and [delivery-plan.md](delivery-plan.md).\n[Checkpoint](explicit-callback-unit/CHECKPOINT.md) | [Validation](explicit-callback-integration/validation.json).\n\n" + summary, 1), encoding="utf-8")
    path = ROOT / "rust/DECISIONS.md"
    text = path.read_text(encoding="utf-8-sig")
    start = text.index("## ADR-136:")
    adr = text[start:].replace("Status: implementation in progress", "Status: complete", 1)
    adr = adr[:adr.index("Consequences:")] + summary + "\nConsequences: This capability is complete; ADR-112 and the existing scope/compatibility decisions remain.\n"
    text = text[:start] + adr
    text = text.replace("Latest completed capability: [Sparse memory images / ADR-135](memory-image-unit/CHECKPOINT.md).", "Latest completed capability: [Explicit concrete callbacks / ADR-136](explicit-callback-unit/CHECKPOINT.md).")
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/delivery-plan.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("Current checkpoint:"), text.index("Active workflow:")
    path.write_text(text[:start] + "Current checkpoint: Explicit concrete callbacks and lazy inputs are complete\nunder ADR-136. [Checkpoint](explicit-callback-unit/CHECKPOINT.md) and\n[validation](explicit-callback-integration/validation.json) contain current results.\nWhole-library migration remains open; retain capability-sized delivery.\n\n" + text[end:], encoding="utf-8")
    with (ROOT / "rust/GLOSSARY.md").open("a", encoding="utf-8") as stream:
        stream.write("\n## Explicit concrete callbacks (ADR-136)\n\n- **Explicit GET event**: `process_memory_callbacks` or `process_register_callbacks`\n  dispatches the corresponding local callbacks without performing a physical read.\n- **Lazy input**: externally sourced concrete state installed by a GET callback\n  before an ARM consumer executes.\n- **Local callback owner**: the Context whose callback container receives an explicit\n  event, independently of the callback owner captured by a copied CPU.\n")
    path = ROOT / "rust/explicit-callback-plan.md"
    text = path.read_text(encoding="utf-8")
    path.write_text(text.replace("Claimed by", "Complete under ADR-136; implemented by", 1), encoding="utf-8")
    shutil.copyfile(AUDIT / "PORT_MAP.md", ROOT / "rust/PORT_MAP.md")
    print(summary, flush=True)


if __name__ == "__main__":
    main()
