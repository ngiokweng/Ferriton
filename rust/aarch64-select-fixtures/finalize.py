"""Publish F4c only after every required capability integration check succeeds."""

import hashlib
import importlib.util
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/aarch64-select-integration"


def edit(name, old, new):
    """Replace one current status while retaining previous checkpoint text."""
    path = ROOT / "rust" / name
    source = path.read_text(encoding="utf-8")
    assert old in source, (name, old)
    path.write_text(source.replace(old, new, 1), encoding="utf-8")


def main():
    """Write the checkpoint and handoff from current measured evidence, then audit sources."""
    receipt = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert receipt["passed"] and receipt["gate"]["passed"]
    assert all(value["passed"] for value in receipt["workspace"].values())
    assert all(value["passed"] for value in receipt["affected_gates"].values())
    assert all(value["mismatches"] == 0 for value in receipt["shadows"].values())
    assert receipt["coverage"]["passed"] and receipt["native_contracts"]["passed"]
    assert receipt["final_retained_rust"]["passed"]
    assert receipt["final_retained_rust"]["cases"] == receipt["retained"]["cases"]
    assert len(receipt["coverage"]["new_native_handler_ids"]) == 9
    for name, wanted in receipt["source_sha256"].items():
        assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted, name
    cases, retained = receipt["cases"], receipt["retained"]
    bench = receipt["bench"][0]
    evidence = f"""All {cases:,} new cases match; gate passes {len(receipt['gate']['checks'])}/12.
All four shadow modes have zero mismatches. All {retained['adapters']} retained
adapters freshly match {retained['cases']:,} native/Rust cases; affected
F1/F2/F3/F4a/F4b/NOP gates pass. The measured map has {receipt['map_adapters']}
adapters/{cases + retained['cases']:,} cases with unchanged recording source pins.
Twelve public capability tests and one transport test join
{receipt['workspace']['tests']['passed_tests']:,} passing workspace tests.
Fmt, locked offline all-target check, warnings-denied Clippy and debug/release
builds pass. Isolated fixtures average {bench['original_ns']/1000:.3f} us native
versus {bench['rust_ns']/1000:.3f} us Rust, {bench['speedup']:.2f}x including setup,
observations, JSON, traversal and bridge. This measures the characterization
fixture, not application speed."""
    capability = """The binding-free owner/scoped Instruction/BasicBlock processing and prepared
semantics APIs now execute scalar W/X CSEL, CSINC, CSINV, CSNEG and decoded
CINC, CINV, CNEG, CSET, CSETM aliases. Public programs compare symbolic/tainted
values, select signed maxima and unsigned minima without branches, construct
condition masks and store results. No new public API is required.

All native conditions reuse the exact predicates and flag-read order. Sources
are read before flags, with two separate reads for CNEG. CINC/CSET/CSETM use
flag-only taint; CINV/CNEG retain existing destination taint; the four base
handlers combine both sources and ignore flag taint. These queries occur
after publication callbacks. Selection preserves conditionTaken and NZCV and
adds no path constraint. AL/default selects the first expression without flag
reads or an ITE. Partial failures retain completed stages. Existing malformed
operand, safe borrow and migration-domain errors remain explicit. No unsafe
or production dependency is added."""
    remaining = """F1-F3 and F4a-F4c are delivered. Remaining F4 families include ARM32
logical/other shifts and additional arithmetic, general bitfields, conditional
comparisons, other memory handlers and SIMD. Solver/LLVM, active lifecycle/
suspended aliases and new targets remain open. Whole-library migration is
incomplete. Continue with one coherent workload capability under ADR-112
and rust-anything."""
    checkpoint = f"""# F4c: AArch64 conditional selection programs

Complete under ADR-118, 2026-11-25; claim `codex-f4c-2026-11-25` is done.

## Public capability

{capability}

Production: `arm-context-core/src/execution_select.rs` and shared dispatch
in `execution.rs`; [public tests](../arm-context-core/tests/aarch64_select.rs).
The retained migration-gap test now uses unported UBFX instead of CSEL;
its previous source and unchanged assertion remain in the before-image.

## Fresh evidence

{evidence}

[Validation](../aarch64-select-integration/validation.json) |
[Gate](../aarch64-select-integration/gate.json) |
[Retained corpora](../aarch64-select-integration/retained.json) |
[Affected gates](../aarch64-select-integration/affected-gates.json) |
[Coverage](../aarch64-select-integration/coverage.json) |
[Native edge contracts](../aarch64-select-integration/native-contracts.json) |
[Measured map](../aarch64-select-integration/PORT_MAP.md) |
[Preservation](../aarch64-select-integration/preservation.json).

## Oracle and finite coverage

All 228 input-only programs succeed in native observations. There are 21,888
structured requests and 211 generated invalid requests. All native observations
repeated exactly and were sealed before production dispatch edits. Ground truth
is solver-free pinned Triton `0ff0315021c416995e169334b25eb84f818caaeb`.
The four base handlers cover all 16 encoded conditions, all 16 flag combinations,
both widths, overlaps and zero-register forms. Aliases cover representative
inverse conditions and destination/source overlap. Six complete workloads
compose existing compare, memory and logical handlers around selection.

Prepared block routes use the source-derived IrBuilder loop over real native
handlers because Python exposes no corresponding overload. Native and Rust
share input bytecode and observation serialization, not computed results.
ADR-029 retains all equivalent-key effect members without pointer ordering.

The corpus compares complete AST/effects, NZCV, concrete/symbolic/taint/path
state, modes, callbacks, replacement roots, reentry and partial failures.
Supplemental native checks independently confirm 144 source/flag/destination
taint combinations and CNEG's duplicate read with mutation between reads.
Public Rust tests independently check truth tables, wrapping values, those
taint policies, duplicate reads, flag-only symbolization, usable workloads,
publication failures and prepared/borrow boundaries. Arbitrary graph edits,
manually decorated prepared shift/extension metadata, destructor lifetimes
and every possible input are not established.

Historical sources, observations, bindings and receipts retain entry bytes
or exact before-images. The preservation receipt separately records the
entry/current hashes of one regenerated historical Cargo cache rlib; no
source, observation or receipt is exempted. No expected output, tolerance, known difference,
gate waiver or source activation changes.
Research: [pinned contracts](../research/aarch64-select-contracts.md).

## Reproduce

```powershell
$f4cPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f4cPythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f4cPythonRoot/python.exe"
& "$f4cPythonRoot/python.exe" rust/aarch64-select-fixtures/native_contracts.py
& "$f4cPythonRoot/python.exe" rust/aarch64-select-fixtures/coverage.py
& "$f4cPythonRoot/python.exe" rust/aarch64-select-unit/verify.py
```

Use `--phase` for individual phases. Keep compilation and DLL-loaded checks
in separate processes. Locked offline workspace checks cover the gate warning
about no unit-local lockfile. Preserve historical verifier receipts.

## Remaining scope

{remaining}
"""
    (ROOT / "rust/aarch64-select-unit/CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/DECISIONS.md"
    source = path.read_text(encoding="utf-8")
    assert "## ADR-118:" not in source
    source += f"""\n## ADR-118: Deliver AArch64 conditional selection programs

Status: accepted and implemented (2026-11-25).

Context: The user continued rust-anything after F4b. ADR-112 groups related
native handlers and their callers into one usable capability; F4c delivers
conditional selection within the accepted ARM execution scope.

Decision: {capability}

{evidence}

[Checkpoint](aarch64-select-unit/CHECKPOINT.md) |
[Validation](aarch64-select-integration/validation.json).
The checkpoint states the exact oracle, finite coverage and preservation
boundaries. No behavior difference, tolerance or source activation is introduced.

Consequences: {remaining}
"""
    path.write_text(source, encoding="utf-8")
    edit("MAP.md", "| F4c: AArch64 conditional selection | Claimed by `codex-f4c-2026-11-25` | [Acceptance, dependencies and test impact](aarch64-select-plan.md). |",
         "| F4c: AArch64 conditional selection | Done, ADR-118; `codex-f4c-2026-11-25` | [Public workloads and validation](aarch64-select-unit/CHECKPOINT.md). |")
    edit("MAP.md", "ADR-117 is the latest completed implementation checkpoint.",
         "ADR-118 is the latest completed implementation checkpoint.\n\n" + evidence +
         "\n\n[Current checkpoint](aarch64-select-unit/CHECKPOINT.md).\n\n" + remaining +
         "\n\nThe following ADR-117 results are historical.")
    edit("HANDOFF.md", "## Active handoff: F4b complete", "## Previous handoff: F4b complete")
    edit("HANDOFF.md", "# Handoff\n", f"""# Handoff

## Active handoff: F4c complete (ADR-118, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
F4c is complete under `codex-f4c-2026-11-25`.
[Checkpoint](aarch64-select-unit/CHECKPOINT.md) |
[Validation](aarch64-select-integration/validation.json) |
[Measured map](aarch64-select-integration/PORT_MAP.md).

{evidence}

{remaining}

Reproduce with `aarch64-select-unit/verify.py` as in its checkpoint.
Preserve historical recordings, bindings, receipts and entry before-images.
The preservation receipt records one regenerated historical Cargo cache rlib.
No source/observation/receipt exception, activation or known difference.
""")
    edit("delivery-plan.md", "Other F4 families remain open. Use MAP for the current claim and implementation state.",
         "F4c is complete under ADR-118: [AArch64 conditional selection programs](aarch64-select-unit/CHECKPOINT.md).\nOther F4 families remain open. Use MAP for the current claim and implementation state.")
    edit("semantics-plan.md", "[latest checkpoint](aarch64-arithmetic-unit/CHECKPOINT.md). F4b arithmetic programs completed under ADR-117.",
         "[latest checkpoint](aarch64-select-unit/CHECKPOINT.md). F4b arithmetic (ADR-117) and F4c conditional selection (ADR-118) are complete.")
    edit("aarch64-select-plan.md", "Claim: `codex-f4c-2026-11-25`, in progress", "Claim: `codex-f4c-2026-11-25`, complete under ADR-118")
    with (ROOT / "rust/GLOSSARY.md").open("a", encoding="utf-8") as stream:
        stream.write("\n## AArch64 conditional selection (ADR-118)\n\n"
                     "F4c groups CSEL/CSINC/CSINV/CSNEG and CINC/CINV/CNEG/CSET/CSETM aliases. "
                     "Selection uses native condition ASTs without creating paths; alias-specific "
                     "taint policies are preserved in `execution_select.rs`.\n")
    spec = importlib.util.spec_from_file_location("f4c_final_audit", ROOT / "rust/aarch64-select-unit/verify.py")
    verifier = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(verifier)
    verifier.preserve()
    verifier.write(AUDIT / "final-audit.json", dict(passed=True,
        current_sources_match_validation=True, preservation=verifier.read(AUDIT / "preservation.json"),
        checkpoint_sha256=verifier.digest(ROOT / "rust/aarch64-select-unit/CHECKPOINT.md")))
    print(evidence)


if __name__ == "__main__":
    main()
