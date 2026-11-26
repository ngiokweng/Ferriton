"""Publish the architecture capability only after its full milestone passes."""

import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/architecture-info-integration"
UNIT = ROOT / "rust/architecture-info-unit"


def main():
    """Update the current checkpoint, ADR and handoff from measured evidence."""
    validation = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert validation["passed"]
    cases = validation["cases"]
    final = validation["final-rust-replay"]
    retained = validation["retained"]
    tests = validation["workspace"]["tests"]["passed_tests"]
    gates = len(validation["affected-gates"])
    bench = validation["bench"][0]
    summary = f"""ARM architecture inspection and patch preparation are complete under ADR-133
and `codex-architecture-info-2026-11-26`. Owner/scoped APIs expose runtime
architecture validity, endianness, sizes, register/parent inventories, ID/value
classification, parent resolution and raw NOP construction. The binding-free
example selects AArch64, ARM and Thumb at runtime, executes a prepared NOP,
preserves input 37 and advances PC by four, four and two bytes respectively.

All {cases:,} new native cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All {retained['adapters']} retained native/Rust corpora freshly match
{retained['cases']:,} cases. The same final build matches {final['cases']:,} cases across
{final['adapters']} adapters, bound to source, recording and DLL hashes before and after
replay. All {gates} affected gates, workspace fmt/check, warnings-denied Clippy,
{tests:,} tests and debug/release builds pass. Eight new public tests include
12 independent execution workloads; native audits add
{validation['coverage']['independent_checks']:,} independent invariant/arithmetic checks.

The complete fixture measures {bench['original_ns']/1000:.3f} us native versus
{bench['rust_ns']/1000:.3f} us Rust ({bench['speedup']:.2f}x), including owner setup, queries,
JSON, caller work and bridge. This does not measure isolated API or application speed.

Unconfigured queries retain native zero/false defaults and distinct guards.
Register count is the native global ID bound, not inventory length. Value-parent
lookup honors the supplied parent ID; classification uses only the supplied ID.
Inventories are owned Rust snapshots sorted by ID under the retained membership
boundary; native unordered-map and pointer-set iteration order is not promised.
The raw NOP factory leaves Thumb IT decoder state intact.

Prior artifacts, recordings, generated bindings and native source pins remain
intact. No new production dependency, tolerance, known difference, activation
or historical gate waiver is introduced. Whole-library migration remains
incomplete; instruction-form, lifecycle/alias, solver/LLVM, DOT and release-target
boundaries remain. This capability claim is complete; no capability is claimed.
Continue with one coherent capability under ADR-112.
"""
    checkpoint = "# ARM architecture inspection and patch preparation\n\n" + summary + """
Implementation: [architecture_info.rs](../arm-context-core/src/architecture_info.rs)
adds owner/scoped public metadata and factory methods. The private CPU facade
reuses its already verified metadata inventories. Existing `gpr_bit_size` and
numeric/named register lookup now preserve their native unconfigured behavior.
The public API retains the existing Result signature of `gpr_bit_size`.

Finite native coverage includes all global IDs 0..1436 plus two outside that
range, unconfigured/AArch64/ARM/Thumb owners, direct/scoped entry, caller-supplied
parent metadata, inventories, raw constructor defaults, four input values,
NOP processing and direct architecture/Thumb switches. Public Rust tests add
owned snapshot independence, flag/register partition, alias resolution,
callback-free metadata, scoped execution and active IT decoder preservation.
Arbitrary invalid enum casts, native pointer identities/order and replacing a
suspended CPU from its callback remain outside the existing boundaries.

The original Python binding omits numeric predicates and the NOP factory.
A separate C++ observer calls the exact pinned methods. Its NOP byte result
uses the same public Instruction constructor as the original raw constants;
no decoder is substituted for the factory. Original source is unchanged.
Every native recording was repeated twice before implementation. No expected
case was edited. A separate six-name native guard supplement and the public
unconfigured test cover named lookup errors, including an embedded NUL input.
This supplement checks the unconfigured guard only, not configured Python NUL
conversion. Entry before-images detach historical staging hardlinks.
Replay receipts bind every retained adapter to the same source/recording/DLL
fingerprint and verify that fingerprint again after replay.

[Plan](../architecture-info-plan.md) |
[Contracts](../research/architecture-info-contracts.md) |
[Validation](../architecture-info-integration/validation.json) |
[Gate](../architecture-info-integration/gate.json) |
[Diff](../architecture-info-integration/diff.json) |
[Coverage](../architecture-info-integration/coverage.json) |
[Final replay](../architecture-info-integration/final-rust-replay.json) |
[Affected gates](../architecture-info-integration/affected-gates.json) |
[Shadows](../architecture-info-integration/shadows.json) |
[Preservation](../architecture-info-integration/preservation.json) |
[Measured map](../architecture-info-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/architecture_info.rs).

Run the binding-free example:

```powershell
cargo run -p ferriton-arm-context-core --example architecture_info --locked --offline
```

Reproduce the complete milestone:

```powershell
$infoPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
$env:PYTHONUTF8 = '1'
& $infoPython rust/architecture-info-unit/verify.py
```

Use `--phase replays` to resume the source-bound corpus workers. Source,
recording or DLL changes invalidate their earlier per-unit receipts.
"""
    (UNIT / "CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("## Current claim:"), text.index("## Previous checkpoint:")
    text = text[:start] + "## Current checkpoint: ARM architecture inspection (ADR-133)\n\n" + summary + "\n[Checkpoint](architecture-info-unit/CHECKPOINT.md) |\n[Validation](architecture-info-integration/validation.json).\n\n" + text[end:]
    text = text.replace("| Concrete-state transplant and ARM consumers |", "| ARM architecture inspection and patch preparation | Done, ADR-133; `codex-architecture-info-2026-11-26` | [Capability and validation](architecture-info-unit/CHECKPOINT.md). |\n| Concrete-state transplant and ARM consumers |", 1)
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    text = path.read_text(encoding="utf-8-sig").replace("## Active handoff:", "## Previous handoff:", 1)
    text = text.replace("# Handoff\n", "# Handoff\n\n## Active handoff: ARM architecture inspection complete (ADR-133, 2026-11-26)\n\nLoad rust-anything and [delivery-plan.md](delivery-plan.md).\n[Checkpoint](architecture-info-unit/CHECKPOINT.md) | [Validation](architecture-info-integration/validation.json).\n\n" + summary, 1)
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/DECISIONS.md"
    text = path.read_text(encoding="utf-8-sig")
    start = text.index("## ADR-133:")
    adr = text[start:].replace("Status: implementation in progress", "Status: complete", 1)
    adr = adr[:adr.index("Consequences:")] + summary + "\nConsequences: The capability is complete; ADR-112 and existing scope/compatibility decisions remain.\n"
    text = text[:start] + adr
    text = text.replace("Latest completed capability: [Concrete-state transplant / ADR-132](concrete-state-unit/CHECKPOINT.md).", "Latest completed capability: [ARM architecture inspection / ADR-133](architecture-info-unit/CHECKPOINT.md).")
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/delivery-plan.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("Current checkpoint:"), text.index("Active workflow:")
    text = text[:start] + "Current checkpoint: ARM architecture inspection and patch preparation are complete\nunder ADR-133. [Checkpoint](architecture-info-unit/CHECKPOINT.md) and\n[validation](architecture-info-integration/validation.json) contain current results.\nWhole-library migration remains open; retain capability-sized delivery.\n\n" + text[end:]
    path.write_text(text, encoding="utf-8")
    with (ROOT / "rust/GLOSSARY.md").open("a", encoding="utf-8") as stream:
        stream.write("\n## Runtime architecture inspection (ADR-133)\n\n- **Register count**: native global register-ID bound, not selected inventory size.\n- **Canonical parent**: parent resolved from CPU metadata for an ID; a supplied\n  Register value instead resolves the parent ID stored in that value.\n- **Raw NOP**: a fresh Instruction containing architecture/Thumb-selected bytes\n  and default metadata; it does not consume decoder state before processing.\n- **Owned inventory**: ID-sorted Register snapshots, independent of CPU lifetime,\n  preserving membership without promising native pointer-set iteration order.\n")
    path = ROOT / "rust/architecture-info-plan.md"
    text = path.read_text(encoding="utf-8")
    path.write_text(text.replace("Claimed by", "Complete under ADR-133; implemented by", 1), encoding="utf-8")
    shutil.copyfile(AUDIT / "PORT_MAP.md", ROOT / "rust/PORT_MAP.md")
    print(summary, flush=True)


if __name__ == "__main__":
    main()
