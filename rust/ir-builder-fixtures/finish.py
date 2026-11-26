"""Publish the complete-module checkpoint only from passing source-bound evidence."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/ir-builder-integration"
UNIT = ROOT / "rust/ir-builder-unit"


def main():
    """Complete the module claim while preserving the active whole-module policy."""
    validation = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert validation["passed"] and validation["gate"]["passed"]
    assert all(row["passed"] for row in validation["workspace"].values())
    assert all(row["passed"] for row in validation["affected-gates"].values())
    final, coverage, bench = validation["final-rust-replay"], validation["coverage"], validation["bench"][0]
    for group in [validation["source_sha256"]] + [final[k] for k in ("source_sha256", "artifact_sha256", "recording_sha256")]:
        for name, wanted in group.items():
            assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted, name
    summary = f"""The complete common ARM IR-builder module is delivered under ADR-138 and
`codex-ir-builder-2026-11-26`, within the existing typed ARM contract.
`IrBuilder` borrows the configured Context; owner/scoped APIs expose native
pre/post phases, prepared instruction/block construction and shared cleanup.
Existing ARM dispatch and engine ownership are reused. Custom symbolic
register/store effects compute 37 + 5 = 42, and ordinary execution consumes
that result to produce 43 on AArch64, ARM and Thumb.

All {validation['cases']:,} new native cases match; gate passes 12/12 and four
shadow modes report zero mismatches. All {validation['retained']['adapters']}
retained native/Rust corpora freshly match {validation['retained']['cases']:,}
cases. The same final build matches {final['cases']:,} cases across
{final['adapters']} adapters, with source, recording and DLL fingerprints
checked before and after replay. All {len(validation['affected-gates'])} affected
gates, workspace fmt/check, warnings-denied Clippy, {validation['workspace']['tests']['passed_tests']:,}
tests and debug/release builds pass. {coverage['public_tests']} public tests,
three standalone ARM workloads, {coverage['native_execution_workloads']} native
consumer observations and {coverage['independent_checks']:,} independent checks
cover the module's declared contract.

Complete-fixture timing is {bench['original_ns']/1000:.3f} us native versus
{bench['rust_ns']/1000:.3f} us Rust ({bench['speedup']:.2f}x), including setup,
custom effects, cleanup, callback observations, caller work, JSON and bridge.
This does not measure isolated APIs or application performance.

Direct pre clears effects before a zero-address PC callback and leaves LEAs,
undefined registers and sticky metadata unchanged. Ordinary builds still
initialize LEAs before pre. Post retains native mode precedence, expression
removal, taint and garbage collection. Borrowed views retain Context ownership;
null raw-pointer constructor inputs and injected allocation failure are outside
the typed facade. Prior instruction-form, active lifecycle/alias, solver/LLVM,
DOT and release-target boundaries remain; whole-library migration is incomplete.

Historical artifacts, native sources and previous recordings remain intact.
The new recording's callback fixture extraction preserves every expected byte
and is archived with its initial source/seal and gate diagnostic. No behavior
normalization, tolerance, known difference, gate waiver, production dependency
or source activation is introduced. This module claim is complete; no next
module is claimed. Continue with complete modules under ADR-137.
"""
    links = """
[Module inventory](../ir-builder-plan.md) |
[Native contracts](../research/ir-builder-contracts.md) |
[Validation](../ir-builder-integration/validation.json) |
[Diff](../ir-builder-integration/diff.json) |
[Gate](../ir-builder-integration/gate.json) |
[Affected gates](../ir-builder-integration/affected-gates.json) |
[Final replay](../ir-builder-integration/final-rust-replay.json) |
[Shadows](../ir-builder-integration/shadows.json) |
[Coverage](../ir-builder-integration/coverage.json) |
[Preservation](../ir-builder-integration/preservation.json) |
[Measured map](../ir-builder-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/ir_builder.rs).

Run the binding-free consumer:

```powershell
cargo run -p ferriton-arm-context-core --example custom_ir --locked --offline
```

Reproduce the complete module milestone:

```powershell
$builderPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
$env:PYTHONUTF8 = '1'
$env:PYO3_PYTHON = $builderPython
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$(Split-Path $builderPython);$env:PATH"
& $builderPython rust/ir-builder-unit/verify.py
```

`--phase replays` resumes only receipts for unchanged source, recordings and
build artifacts. The original source remains reference; no native fallback
is present in the production dependency closure.
"""
    (UNIT / "CHECKPOINT.md").write_text("# Complete ARM IR-builder module checkpoint\n\n" + summary + "\n" + links, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("## Current module claim:"), text.index("## Previous checkpoint: Explicit")
    text = text[:start] + "## Current checkpoint: Complete ARM IR-builder module (ADR-138)\n\n" + summary + "\n[Checkpoint](ir-builder-unit/CHECKPOINT.md) | [Validation](ir-builder-integration/validation.json).\n\n" + text[end:]
    text = text.replace("This is a workflow update. ADR-136 remains the last completed implementation;\nno new module is claimed or implemented. Earlier capability checkpoints and\ntheir measurements below remain historical evidence. The previous handoff's\ncustom-semantics lifecycle suggestion belongs inside a complete IR-builder /\nexecution-integration module inventory, not another standalone API slice.", "ADR-138 completes the first whole-module delivery under this policy. Earlier\ncapability checkpoints and their measurements remain historical evidence.\nThe custom-semantics lifecycle suggestion was integrated into the complete\nIR-builder module contract.")
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    text = path.read_text(encoding="utf-8-sig").replace("## Active handoff:", "## Previous handoff:", 1)
    path.write_text(text.replace("# Handoff\n", "# Handoff\n\n## Active handoff: Complete ARM IR-builder module (ADR-138, 2026-11-26)\n\nLoad rust-anything, [port rules](RULES.md) and [delivery-plan.md](delivery-plan.md).\n[Checkpoint](ir-builder-unit/CHECKPOINT.md) | [Validation](ir-builder-integration/validation.json).\n\n" + summary, 1), encoding="utf-8")
    path = ROOT / "rust/DECISIONS.md"
    text = path.read_text(encoding="utf-8-sig")
    start = text.index("## ADR-138:")
    adr = text[start:].replace("Status: implementation in progress", "Status: complete", 1)
    text = text[:start] + adr + "\n" + summary
    text = text.replace("Latest completed capability: [Explicit concrete callbacks / ADR-136](explicit-callback-unit/CHECKPOINT.md).", "Latest completed module: [ARM IR Builder / ADR-138](ir-builder-unit/CHECKPOINT.md).")
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/delivery-plan.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("Current checkpoint:"), text.index("Active workflow:")
    path.write_text(text[:start] + "Current checkpoint: The complete common ARM IR-builder module is delivered\nunder ADR-138. [Checkpoint](ir-builder-unit/CHECKPOINT.md) and\n[validation](ir-builder-integration/validation.json) contain current results.\nWhole-library migration remains open; continue with complete modules.\n\n" + text[end:], encoding="utf-8")
    path = ROOT / "rust/ir-builder-plan.md"
    path.write_text(path.read_text(encoding="utf-8").replace("Claim:", "Complete under ADR-138; claim:", 1) + "\nAll in-scope inventory rows above are complete. See [checkpoint](ir-builder-unit/CHECKPOINT.md) for source-bound validation and remaining compatibility boundaries.\n", encoding="utf-8")
    shutil.copyfile(AUDIT / "PORT_MAP.md", ROOT / "rust/PORT_MAP.md")
    print(summary, flush=True)


if __name__ == "__main__":
    main()
