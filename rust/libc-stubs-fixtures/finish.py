"""Publish the complete module only from passing source-bound integration receipts."""

import hashlib
import json
from pathlib import Path
import shutil

ROOT = Path(__file__).resolve().parents[2]
UNIT = ROOT / "rust/libc-stubs-unit"
AUDIT = ROOT / "rust/libc-stubs-integration"


def main():
    """Close the module claim and publish measured outcomes, including the slowdown."""
    validation = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert validation["passed"] and validation["gate"]["passed"]
    assert all(row["passed"] for row in validation["workspace"].values())
    assert all(row["passed"] for row in validation["affected-gates"].values())
    final, coverage, bench = validation["final-rust-replay"], validation["coverage"], validation["bench"][0]
    for group in [validation["source_sha256"]] + [final[k] for k in ("source_sha256", "artifact_sha256", "recording_sha256")]:
        for name, wanted in group.items(): assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted, name
    summary = f"""The complete ARM libc-stubs module is delivered under ADR-139 and
`codex-libc-stubs-2026-11-26`. The binding-free ARM Context library exposes the
entire original AArch64 libc guest image ({coverage['complete_image_bytes']:,}
bytes), all {coverage['native_symbols']} symbols in native name order, wrapping
symbol relocation and independent mutable `StubImage` snapshots. Source/image
provenance and the upstream license accompany the embedded guest asset.
The native ARM32 namespace has no libc stub; x86 remains outside ADR-001.

All {validation['cases']:,} new native cases match, including every guest byte
and every symbol; gate passes {len(validation['gate']['checks'])}/{len(validation['gate']['checks'])}
and four shadow modes have zero mismatches.
All {validation['retained']['adapters']} retained native/Rust corpora freshly
match {validation['retained']['cases']:,} cases. The same final build matches
{final['cases']:,} cases across {final['adapters']} adapters, with source,
embedded data, recording and DLL hashes checked before and after replay.
All {len(validation['affected-gates'])} affected gates, workspace fmt/check,
warnings-denied Clippy, {validation['workspace']['tests']['passed_tests']:,}
tests and debug/release builds pass. Six public tests, a binding-free strlen
example, {coverage['native_execution_workloads']} native guest-call observations
and {coverage['independent_checks']:,} independent data/result checks validate
the complete data contract and declared caller domain.

The eight executed guest routines are abs, atoi, ffs, memcpy, memset, strcmp,
strlen and toupper. Loading the real image and executing strlen(Ferriton)
returns 8 through the existing memory and instruction engines. Exact native
atoi sign extension and ffs's concrete result dependence are preserved.
All 79 symbol entries and the complete image are available; finite execution
cases do not establish every input to every libc routine.

The complete-fixture benchmark is {bench['original_ns']/1e6:.3f} ms native
versus {bench['rust_ns']/1e6:.3f} ms Rust ({bench['speedup']:.2f}x). Rust is
{bench['rust_ns']/bench['original_ns']:.2f}x slower for this measured workload.
It includes a fresh full-image load, execution, state observations, JSON and
the bridge; it does not measure isolated static lookup APIs or application
performance. This migration is delivered with that limitation recorded and
does not activate a source-language replacement.

Earlier work, historical recordings, generated bindings, receipts and native
source pins remain intact. An initial observer's absent Python count method
was corrected before Rust implementation; the initial source/recording remain
archived. A native tail-slice supplement covers the entire large image and
preserves every prior valid recorded byte as an exact prefix. No tolerance,
known difference, normalization, production dependency or gate waiver is added.
Existing instruction-form, lifecycle/alias, solver/LLVM, DOT-equivalence and
release-target boundaries remain; whole-library migration is incomplete.
This complete-module claim is closed; no next module is claimed.
"""
    links = """
[Module inventory](../libc-stubs-plan.md) |
[Contracts](../research/libc-stubs-contracts.md) |
[Validation](../libc-stubs-integration/validation.json) |
[Diff](../libc-stubs-integration/diff.json) |
[Gate](../libc-stubs-integration/gate.json) |
[Affected gates](../libc-stubs-integration/affected-gates.json) |
[Final replay](../libc-stubs-integration/final-rust-replay.json) |
[Shadows](../libc-stubs-integration/shadows.json) |
[Coverage](../libc-stubs-integration/coverage.json) |
[Benchmark](../libc-stubs-integration/bench.json) |
[Measured map](../libc-stubs-integration/PORT_MAP.md) |
[Public module](../arm-context-core/src/stubs.rs) |
[Public tests](../arm-context-core/tests/libc_stubs.rs).

Run the binding-free consumer:

```powershell
cargo run -p ferriton-arm-context-core --example libc_stubs --locked --offline
```

Reproduce the complete module integration milestone:

```powershell
$stubsPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
$env:PYTHONUTF8 = '1'
& $stubsPython rust/libc-stubs-unit/verify.py
```

`--phase replays` resumes only unchanged source/data/recording/binary receipts.
The production dependency closure contains no Python or native Triton fallback.
"""
    (UNIT / "CHECKPOINT.md").write_text("# Complete ARM libc-stubs module checkpoint\n\n" + summary + "\n" + links, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("## Current module claim:"), text.index("## Previous checkpoint: Complete ARM IR-builder")
    text = text[:start] + "## Current checkpoint: Complete ARM libc stubs (ADR-139)\n\n" + summary + "\n[Checkpoint](libc-stubs-unit/CHECKPOINT.md) | [Validation](libc-stubs-integration/validation.json).\n\n" + text[end:]
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    text = path.read_text(encoding="utf-8-sig").replace("## Active handoff:", "## Previous handoff:", 1)
    text = text.replace("# Handoff\n", "# Handoff\n\n## Active handoff: Complete ARM libc stubs (ADR-139, 2026-11-26)\n\n" + summary + "\n[Checkpoint](libc-stubs-unit/CHECKPOINT.md) | [Validation](libc-stubs-integration/validation.json).\n", 1)
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/DECISIONS.md"
    text = path.read_text(encoding="utf-8-sig")
    text = text.replace("Latest completed module: [ARM IR Builder / ADR-138](ir-builder-unit/CHECKPOINT.md).", "Latest completed module: [ARM libc stubs / ADR-139](libc-stubs-unit/CHECKPOINT.md).", 1)
    start = text.index("## ADR-139:")
    text = text[:start] + text[start:].replace("Status: implementation in progress", "Status: complete", 1)
    path.write_text(text + "\n" + summary + "\nConsequences: Continue with complete modules under ADR-137.\n", encoding="utf-8")
    path = ROOT / "rust/delivery-plan.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("Current checkpoint:"), text.index("Active workflow:")
    text = text[:start] + "Current checkpoint: The complete ARM libc-stubs module is delivered under\nADR-139. [Checkpoint](libc-stubs-unit/CHECKPOINT.md) and\n[validation](libc-stubs-integration/validation.json) contain measured evidence,\nincluding the slower full-image execution benchmark. Whole-library migration\nremains open; continue with complete modules.\n\n" + text[end:]
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/libc-stubs-plan.md"
    text = path.read_text(encoding="utf-8")
    path.write_text(text.replace("One complete module under ADR-137; claim", "Complete under ADR-139 and ADR-137; claim", 1) + "\nEvery inventory row is complete. [Checkpoint](libc-stubs-unit/CHECKPOINT.md) records passing source-bound evidence and the benchmark limitation.\n", encoding="utf-8")
    shutil.copyfile(AUDIT / "PORT_MAP.md", ROOT / "rust/PORT_MAP.md")
    print(f"Completed ADR-139: {validation['cases']} exact new cases; {final['cases']} final replay cases; {bench['speedup']:.2f}x benchmark", flush=True)


if __name__ == "__main__":
    main()
