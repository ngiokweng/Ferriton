"""Publish the completed Context taint checkpoint from its verified receipts."""

import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
AUDIT = ROOT / "rust/context-taint-integration"
UNIT = ROOT / "rust/context-taint-unit"


def main():
    """Update the current map, handoff, ADR and glossary after complete validation."""
    validation = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert validation["passed"]
    count = validation["cases"]
    retained = validation["retained"]
    final = validation["final_replay"]
    tests = validation["workspace"]["tests"]["passed_tests"]
    bench = next(row for row in validation["bench"] if row["fn"] == "complete")
    summary = f"""Context taint inspection, propagation and callback callers are complete under
ADR-130 and `codex-context-taint-2026-11-26`. Owner/scoped Context APIs expose
live byte/register/expression inspection, generic/address setters and all six
assignment/union operand pairs. Native taint-engine guard errors are preserved.
The binding-free ARM caller computes 42 and observes tainted output.

All {count:,} new native cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All {retained['adapters']} retained native/Rust corpora freshly match
{retained['cases']:,} cases. The unchanged final build matches {final['cases']:,} cases across
{final['adapters']} adapters, bound to source, recording and DLL hashes before and after
replay. Twelve affected gates, workspace fmt/check, warnings-denied Clippy,
{tests:,} tests and debug/release builds pass. Eight public tests include 36
independent ARM arithmetic callers and 96 byte-range checks; the native corpus
adds 4,182 independent expression/physical-state checks.

The complete observation fixture measures {bench['original_ns']/1000:.3f} us native versus
{bench['rust_ns']/1000:.3f} us Rust ({bench['speedup']:.2f}x), including setup, execution, queries,
JSON and the bridge. This does not establish isolated API or application speed.

Initial Python missing-method and invalid-kind errors remain recorded unchanged.
A separate C++ observer exposes the omitted generic query/set and raw-range
overloads; complete observations supplement the original corpus. Callback
failures retain taint mutations and native suppression. Production shares the
existing taint/symbolic/CPU owner; its dependency closure contains neither
Python nor the original Triton implementation. No tolerance, known difference,
source activation, production dependency or historical gate waiver is added.

Whole-library migration remains incomplete. Existing finite instruction-form,
lifecycle/alias, solver/LLVM, DOT-equivalence and release-target boundaries
remain. The capability claim is complete; no capability is currently claimed.
Keep subsequent migration work capability-sized under ADR-112.
"""
    checkpoint = "# Context taint inspection, propagation and callback callers\n\n" + summary + """
Implementation: `arm-context-core/src/taint.rs` delegates to the existing
TaintEngine, SymbolicRegistry and owning CPU. Eleven new owner APIs and
matching scoped entry points complete the related inspection/propagation
surface; existing engine access and direct setters now use native checkTaint
guards. Tainted-expression enumeration checks the symbolic engine separately.
Unordered enumeration has no ordering promise. Plain setters change membership;
propagation can update live expression flags independently of membership.

The finite corpus covers AArch64, ARM and Thumb; four scalar/aligned/array/
pointer settings; four taint seeds; five actions; and direct, successful-callback
and failed-callback callers. It records all six propagation pairs, parent aliases,
wrapped byte updates, empty raw queries, unconfigured failures and transport
integer/duplicate-key rules. Public tests additionally verify base/index/segment
pointer queries on empty accesses, live overlap and unequal widths, exact C++
invalid-destination errors, immediate-union flags, retained expression handles
and weak expiry. The Python binding rejects invalid propagation destinations
before the C++ engine; this distinction remains in the characterization seam.

The initial 935 cases remain an exact prefix; 935 independently recorded complete
cases supplement them. Each native recording was replayed twice. Initial
reference/provenance/observer before-images and seals remain available. Caught
callback scaffolding was extracted without changing any expected byte, and its
errors are explicitly covered by the native audit and public tests.

The replay runner saves a receipt per adapter and resumes only when the source,
recording and binary pin is identical. Native/Rust integration and final replay
use one unchanged build; a before/after pin check binds all results to it.
Historical receipts and generated bindings remain unchanged. The current
verification package is outside the production dependency closure.

[Plan](../context-taint-plan.md) |
[Contracts](../research/context-taint-contracts.md) |
[Validation](../context-taint-integration/validation.json) |
[Diff](../context-taint-integration/diff.json) |
[Gate](../context-taint-integration/gate.json) |
[Coverage](../context-taint-integration/coverage.json) |
[Retained regression](../context-taint-integration/retained.json) |
[Final replay](../context-taint-integration/final-rust-replay.json) |
[Affected gates](../context-taint-integration/affected-gates.json) |
[Shadows](../context-taint-integration/shadows.json) |
[Preservation](../context-taint-integration/preservation.json) |
[Measured map](../context-taint-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/context_taint.rs) |
[Public example](../arm-context-core/examples/taint_flow.rs).

Run the binding-free example:

```powershell
cargo run -p ferriton-arm-context-core --example taint_flow --locked --offline
```

Reproduce the milestone with the retained CPython runtime:

```powershell
$taintPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
& $taintPython rust/context-taint-unit/verify.py
```

Use `--phase replays` to resume an interrupted full corpus run. A changed source,
recording or DLL invalidates prior per-adapter receipts automatically.
"""
    (UNIT / "CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("## Current claim:"), text.index("## Active delivery policy")
    text = text[:start] + "## Current checkpoint: Context taint capability (ADR-130)\n\n" + summary + "\n[Checkpoint](context-taint-unit/CHECKPOINT.md) |\n[Validation](context-taint-integration/validation.json).\n\nThe following ADR-129 checkpoint is historical; ADR-112 remains the delivery policy.\n\n" + text[end:]
    text = text.replace("| Context concolic replay and path inspection |", "| Context taint inspection and propagation | Done, ADR-130; `codex-context-taint-2026-11-26` | [Capability and validation](context-taint-unit/CHECKPOINT.md). |\n| Context concolic replay and path inspection |", 1)
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/HANDOFF.md"
    text = path.read_text(encoding="utf-8-sig")
    text = text.replace("## Active handoff:", "## Previous handoff:", 1)
    text = text.replace("# Handoff\n", "# Handoff\n\n## Active handoff: Context taint capability complete (ADR-130, 2026-11-26)\n\nLoad rust-anything and [delivery-plan.md](delivery-plan.md).\n[Checkpoint](context-taint-unit/CHECKPOINT.md) | [Validation](context-taint-integration/validation.json).\n\n" + summary, 1)
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/DECISIONS.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("## ADR-130:"), text.index("Active migration cadence:")
    adr = text[start:end].replace("Status: implementation in progress", "Status: complete")
    adr = adr[:adr.index("Consequences:")] + summary + "\nConsequences: The capability claim is complete. Subsequent work retains ADR-112\nand the existing scope/compatibility decisions.\n"
    text = text[:start] + text[end:]
    text = text.replace("Latest completed capability: [Context concolic replay / ADR-129](concolic-unit/CHECKPOINT.md).", "Latest completed capability: [Context taint / ADR-130](context-taint-unit/CHECKPOINT.md).")
    path.write_text(text.rstrip() + "\n\n" + adr, encoding="utf-8")
    path = ROOT / "rust/delivery-plan.md"
    text = path.read_text(encoding="utf-8-sig")
    start, end = text.index("Current checkpoint:"), text.index("Active workflow:")
    text = text[:start] + "Current checkpoint: Context taint inspection, propagation and callback callers\nare complete under ADR-130. [Checkpoint](context-taint-unit/CHECKPOINT.md) and\n[validation](context-taint-integration/validation.json) contain current results.\nWhole-library migration remains open; retain capability-sized delivery.\n\n" + text[end:]
    path.write_text(text, encoding="utf-8")
    path = ROOT / "rust/GLOSSARY.md"
    with path.open("a", encoding="utf-8") as stream:
        stream.write("\n## Context taint capability (ADR-130)\n\n- **Taint membership**: parent-register and wrapping byte-address sets exposed\n  by `tainted_registers` and `tainted_memory`; independent of physical values.\n- **Expression taint**: a live expression's own flag, enumerated by\n  `tainted_symbolic_expressions`; direct membership setters do not synchronize it.\n- **Pointer taint query**: `is_memory_tainted` includes base/index/segment parent\n  taint when configured; `is_memory_range_tainted` checks raw bytes only.\n- **Manual propagation**: `taint_assignment` and `taint_union` edit the live\n  execution owner and retain native overlap, width and returned-flag behavior.\n")
    path = ROOT / "rust/context-taint-plan.md"
    text = path.read_text(encoding="utf-8")
    path.write_text(text.replace("Claimed by", "Complete under ADR-130; implemented by", 1), encoding="utf-8")
    path = UNIT / "README.md"
    text = path.read_text(encoding="utf-8-sig").replace("## Functions", "[Verified capability and reproduction](CHECKPOINT.md).\n\n## Functions").replace("- `scenario` (`context_taint.py:9`)", "- `scenario`: retained Python binding behavior.\n- `complete`: full observations using public native C++ query overloads.").replace("what the TS code does", "what the original Python observer does")
    path.write_text(text, encoding="utf-8")
    print(summary)


if __name__ == "__main__":
    main()
