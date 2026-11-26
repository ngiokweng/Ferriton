"""Publish the sparse image checkpoint only after every integration check passes."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/memory-image-integration"
UNIT = ROOT / "rust/memory-image-unit"


def main():
    """Update plans and handoff from measured, source-bound validation receipts."""
    validation = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert validation["passed"]
    for fingerprints in [validation["source_sha256"]] + [validation["final-rust-replay"][field] for field in ("source_sha256", "artifact_sha256", "recording_sha256")]:
        for name, wanted in fingerprints.items():
            assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted, name
    final, retained, bench = validation["final-rust-replay"], validation["retained"], validation["bench"][0]
    assert validation["gate"]["passed"] and all(row["passed"] for row in validation["workspace"].values())
    summary = f"""Sparse memory images and range invalidation are complete under ADR-135 and
`codex-memory-image-2026-11-26`. Owner/scoped Context APIs query and clear raw
address/length ranges beyond MemoryAccess's size limit, sharing existing CPU
operations. The binding-free example loads a 96-byte image, executes input 37
to produce 42, invalidates it and reloads a patch producing 43 on AArch64, ARM
and Thumb. It executes instructions decoded from the loaded physical image.

All {validation['cases']:,} new native cases match; gate passes 12/12 and four
shadow modes have zero mismatches. All {retained['adapters']} retained native/Rust
corpora freshly match {retained['cases']:,} cases. The same final build matches
{final['cases']:,} cases across {final['adapters']} adapters, with source, recording
and DLL hashes checked before/after replay. All {len(validation['affected-gates'])}
affected gates, workspace fmt/check, warnings-denied Clippy,
{validation['workspace']['tests']['passed_tests']:,} tests and debug/release builds
pass. Six public tests include six image execution workloads; the native
supplement repeats those six independently checked workloads twice. The range
corpus adds {validation['coverage']['independent_checks']:,} independent membership,
read, retained-state and partial-write checks.

Complete-fixture timing is {bench['original_ns']/1000:.3f} us native versus
{bench['rust_ns']/1000:.3f} us Rust ({bench['speedup']:.2f}x), including owner setup,
physical/symbolic memory, callbacks, range transactions, snapshots, JSON and
the bridge. It does not measure isolated APIs or application performance.

Empty ranges remain defined but require an architecture. Defined zero bytes,
holes and wrapping 64-bit addresses retain native behavior on both CPUs.
Physical clears preserve symbolic bindings, taint and exclusive tags and do
not dispatch concrete callbacks. Detached CPUs still support inspection and
invalidation. Failed reloads retain completed physical writes and native
callback suppression; missing symbolic engines fail after physical publication.

Earlier recordings, bindings, receipts and native source pins remain intact.
Callback fixtures were separated from exported observers after a gate coverage
diagnostic; the original reference/recording are archived, every expected byte
is unchanged and both native recordings were repeated twice. Callback failures
remain explicitly checked by differential cases and an independent partial-write
model. No production dependency, tolerance, known difference, source activation
or historical gate waiver is introduced.

Whole-library migration remains incomplete. Existing instruction-form,
lifecycle/alias, solver/LLVM, DOT-equivalence and release-target boundaries
remain. This capability claim is complete; no capability is currently claimed.
Continue with one coherent capability under ADR-112.
"""
    checkpoint = "# Sparse memory images and range invalidation checkpoint\n\n" + summary + """

[Plan](../memory-image-plan.md) |
[Native contracts](../research/memory-image-contracts.md) |
[Validation](../memory-image-integration/validation.json) |
[Gate](../memory-image-integration/gate.json) |
[Diff](../memory-image-integration/diff.json) |
[Coverage](../memory-image-integration/coverage.json) |
[Native execution supplement](../memory-image-integration/native-supplement.json) |
[Final replay](../memory-image-integration/final-rust-replay.json) |
[Affected gates](../memory-image-integration/affected-gates.json) |
[Shadows](../memory-image-integration/shadows.json) |
[Preservation](../memory-image-integration/preservation.json) |
[Measured map](../memory-image-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/memory_image.rs).

Run the standalone Rust caller:

```powershell
cargo run -p ferriton-arm-context-core --example memory_image --locked --offline
```

Reproduce the integration milestone:

```powershell
$imagePython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
$env:PYTHONUTF8 = '1'
& $imagePython rust/memory-image-unit/verify.py
```

Use `--phase replays` to resume source-bound workers; changed source, recordings
or DLL bytes invalidate their earlier receipts. Historical verifiers remain
unchanged. Native hash-map ordering is compared as sorted sparse membership
under the existing contract; infeasible allocation/range sizes retain prior limits.
"""
    (UNIT / "CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("## Current claim:"), text.index("## Previous checkpoint:")
    text = text[:start] + "## Current checkpoint: Sparse memory images (ADR-135)\n\n" + summary + "\n[Checkpoint](memory-image-unit/CHECKPOINT.md) |\n[Validation](memory-image-integration/validation.json).\n\n" + text[end:]
    anchor = "| Context engine lifecycle and reusable analysis sessions |"
    text = text.replace(anchor, "| Sparse memory images and range invalidation | Done, ADR-135; `codex-memory-image-2026-11-26` | [Capability and validation](memory-image-unit/CHECKPOINT.md). |\n" + anchor, 1)
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    text = path.read_text(encoding="utf-8-sig").replace("## Active handoff:", "## Previous handoff:", 1)
    path.write_text(text.replace("# Handoff\n", "# Handoff\n\n## Active handoff: Sparse memory images complete (ADR-135, 2026-11-26)\n\nLoad rust-anything and [delivery-plan.md](delivery-plan.md).\n[Checkpoint](memory-image-unit/CHECKPOINT.md) | [Validation](memory-image-integration/validation.json).\n\n" + summary, 1), encoding="utf-8")
    path = ROOT / "rust/DECISIONS.md"
    text = path.read_text(encoding="utf-8-sig")
    start = text.index("## ADR-135:")
    adr = text[start:].replace("Status: implementation in progress", "Status: complete", 1)
    adr = adr[:adr.index("Consequences:")] + summary + "\nConsequences: This capability is complete; ADR-112 and the existing scope/compatibility decisions remain.\n"
    text = text[:start] + adr
    text = text.replace("Latest completed capability: [Context engine lifecycle / ADR-134](engine-lifecycle-unit/CHECKPOINT.md).", "Latest completed capability: [Sparse memory images / ADR-135](memory-image-unit/CHECKPOINT.md).")
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/delivery-plan.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("Current checkpoint:"), text.index("Active workflow:")
    path.write_text(text[:start] + "Current checkpoint: Sparse memory images and range invalidation are complete\nunder ADR-135. [Checkpoint](memory-image-unit/CHECKPOINT.md) and\n[validation](memory-image-integration/validation.json) contain current results.\nWhole-library migration remains open; retain capability-sized delivery.\n\n" + text[end:], encoding="utf-8")
    with (ROOT / "rust/GLOSSARY.md").open("a", encoding="utf-8") as stream:
        stream.write("\n## Sparse memory images (ADR-135)\n\n- **Defined range**: every physical byte has sparse-map membership, including zero\n  values; an empty range is defined after the architecture guard.\n- **Physical invalidation**: `clear_memory_area` erases an address/length range,\n  preserving symbolic bindings, taint, exclusive tags and concrete callbacks.\n- **Image reload**: area publication followed by symbolic concretization, with\n  native partial writes retained on callback or missing-engine errors.\n")
    path = ROOT / "rust/memory-image-plan.md"
    text = path.read_text(encoding="utf-8")
    path.write_text(text.replace("Claimed by", "Complete under ADR-135; implemented by", 1), encoding="utf-8")
    shutil.copyfile(AUDIT / "PORT_MAP.md", ROOT / "rust/PORT_MAP.md")
    print(summary, flush=True)


if __name__ == "__main__":
    main()
