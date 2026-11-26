"""Publish the capability checkpoint only after the complete validation receipt passes."""

import hashlib
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
RUST = ROOT / "rust"
AUDIT = RUST / "concolic-integration"


def main():
    """Bind the handoff to verified implementation bytes and mark the single claim complete."""
    assert not (AUDIT / "handoff.json").exists(), "Checkpoint already completed"
    result = json.loads((AUDIT / "validation.json").read_text(encoding="utf-8"))
    assert result["passed"]
    for name, wanted in result["source_sha256"].items():
        assert hashlib.sha256((ROOT / name).read_bytes()).hexdigest() == wanted, name
    count = result["cases"]
    retained = result["retained"]["cases"]
    total = result["final_replay"]["cases"]
    tests = result["workspace"]["tests"]["passed_tests"]
    bench = result["bench"][0]
    timing = f'{bench["original_ns"] / 1000:,.3f} us native versus {bench["rust_ns"] / 1000:,.3f} us Rust ({bench["speedup"]:.2f}x)'
    summary = f'''Context concolic replay and path inspection is complete under ADR-129 and
`codex-concolic-2026-11-26`. One capability includes 26 owner APIs and matching
scoped callback entry points: symbolic input updates, register/memory
reevaluation, expression/variable lookup and slicing, path queries and edits.
The binding-free example changes an input from 37 to 1 to 100 and obtains
symbolic results 42, 6 and 105 while the physical result remains 42.

All {count:,} new native cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All 74 retained native/Rust corpora freshly match
{retained:,} cases. Final rebuilt Rust replay matches {total:,} cases across
75 adapters, bound to final source and DLL hashes. Nine affected gates,
workspace fmt/check, warnings-denied Clippy, {tests:,} tests and debug/release
builds pass. Eight public tests and 5,400 independent native integer/path
checks cover the acceptance scenarios. Production dependencies contain neither
Python nor the original Triton implementation.

Complete fixture timing is {timing}, including program setup,
execution, repeated graph/path observations, JSON and the bridge. This does
not establish isolated API or application speed.

Input changes reevaluate retained ASTs and synchronize the input's original
physical location; they do not rerun the program or replace recorded taken
metadata. Callback failures preserve updated graph values before the physical
write and retain native callback suppression. Earlier recordings, source pins,
generated bindings and receipts remain intact. No tolerance, known difference
or source activation is introduced. Existing instruction-form, lifecycle,
duplicate-alias, solver/LLVM, DOT-equivalence and release-target boundaries
remain. Whole-library migration is incomplete; no capability is currently
claimed. Keep subsequent units capability-sized under ADR-112.
'''
    checkpoint = '''# Context concolic replay and path inspection

''' + summary + '''
The implementation lives in `arm-context-core/src/concolic.rs` and reuses the
existing registry, AST, path and CPU services. A single generated PyO3 package
provides characterization transport; it is outside the production dependency
closure. Only local package/dependency entries are added to the lockfile.

The finite native corpus covers AArch64, ARM and Thumb, five boundary inputs,
three memory modes, four callback modes and five path/input actions, plus
generated invalid requests. It checks physical versus symbolic state,
ascending byte reads, expressions retained by instruction owners, SSA slices,
unique alias/name lookups, missing IDs, invalid ranges and input overflow.
Public tests also cover all 26 unconfigured-engine errors, copied path thread
and NUL-bearing comments, weak expression expiry, resymbolization and callback
reentry. Reevaluating symbolic output leaves physical output commits explicit.

The pinned Python binding omits native path range/thread overloads; a small
C++ observer calls them directly. Python's signed thread transport and NUL
comment truncation stay in the verification seam; public Rust retains native
u32 thread metadata and length-aware strings. An observer-only callback
extraction refreshes source provenance while preserving every initial expected
byte. The initial seal and before-images are retained. Native errors captured
as JSON are independently audited in the coverage receipt. Size accounting
uses the actual C++ Context/registry/path sources behind the Python seam;
no gate check is waived.

[Plan](../concolic-plan.md) |
[Contracts](../research/concolic-contracts.md) |
[Validation](../concolic-integration/validation.json) |
[Diff](../concolic-integration/diff.json) |
[Gate](../concolic-integration/gate.json) |
[Coverage](../concolic-integration/coverage.json) |
[Retained regression](../concolic-integration/retained.json) |
[Final Rust replay](../concolic-integration/final-rust-replay.json) |
[Affected gates](../concolic-integration/affected-gates.json) |
[Shadows](../concolic-integration/shadows.json) |
[Preservation](../concolic-integration/preservation.json) |
[Measured map](../concolic-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/concolic.rs) |
[Public example](../arm-context-core/examples/concolic_replay.rs).

Run the binding-free example:

```powershell
cargo run -p ferriton-arm-context-core --example concolic_replay --locked --offline
```

Reproduce the complete milestone with the retained CPython runtime:

```powershell
$concolicPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
& $concolicPython rust/concolic-unit/verify.py
```

The verifier supports isolated `--phase` runs. Recording scripts refuse to
replace seals. Original sources stay as reference.
'''
    (RUST / "concolic-unit/CHECKPOINT.md").write_text(checkpoint, encoding="utf-8")
    path = RUST / "MAP.md"
    source = path.read_text(encoding="utf-8")
    start = source.index("Active claim: `codex-concolic-2026-11-26`")
    end = source.index("The user requested capability-sized", start)
    source = source[:start] + summary + '\n[Current checkpoint](concolic-unit/CHECKPOINT.md) |\n[Validation](concolic-integration/validation.json).\n\n' + source[end:]
    source = source.replace("| ARM basic-block simplification |", "| Context concolic replay and path inspection | Done, ADR-129; `codex-concolic-2026-11-26` | [Usable capability and validation](concolic-unit/CHECKPOINT.md). |\n| ARM basic-block simplification |", 1)
    source = source.replace("ADR-128 is the latest completed implementation checkpoint.", "ADR-129 is the latest completed implementation checkpoint. The ADR-128 results below are historical.")
    path.write_text(source, encoding="utf-8")
    path = RUST / "HANDOFF.md"
    source = path.read_text(encoding="utf-8").replace("## Active handoff: ARM block simplification", "## Previous handoff: ARM block simplification", 1)
    source = source.replace("# Handoff\n", "# Handoff\n\n## Active handoff: Context concolic replay complete (ADR-129, 2026-11-26)\n\nLoad rust-anything and [delivery-plan.md](delivery-plan.md).\n[Checkpoint](concolic-unit/CHECKPOINT.md) | [Validation](concolic-integration/validation.json).\n\n" + summary, 1)
    path.write_text(source, encoding="utf-8")
    path = RUST / "DECISIONS.md"
    source = path.read_text(encoding="utf-8").replace("Latest completed capability: [ARM block simplification / ADR-128](block-simplification-unit/CHECKPOINT.md).", "Latest completed capability: [Context concolic replay / ADR-129](concolic-unit/CHECKPOINT.md).")
    source += '''
## ADR-129: Deliver Context concolic replay and path inspection together

Status: complete (2026-11-26).

Context: The user requested continuing rust-anything with larger migration
units after ADR-128. Symbolic execution existed, but input replay, value
inspection and path editing required callers to combine lower-level engines.

Decision: Deliver free/register/memory input updates, symbolic values,
expression/variable lookup and slicing, path queries/edits and scoped callback
entry points as one usable capability. Reuse production cores and one
characterization seam. Preserve graph-before-physical callback ordering,
native failures and original path metadata, without a solver or program rerun.

''' + summary + '''
Consequences: The capability claim is complete. Existing native-form,
lifecycle, alias-order, DOT, solver/LLVM and target decisions remain in force.
No new registry package, source activation or behavior exception is approved.
Subsequent migration work remains capability-sized under ADR-112.
'''
    path.write_text(source, encoding="utf-8")
    for name, marker in (("delivery-plan.md", "Active workflow:"), ("semantics-plan.md", "Current delivery granularity")):
        path = RUST / name
        source = path.read_text(encoding="utf-8")
        title = source[:source.index("\n\n")]
        source = title + '\n\nCurrent checkpoint: Context concolic replay and path inspection is complete\nunder ADR-129. [Checkpoint](concolic-unit/CHECKPOINT.md) and\n[validation](concolic-integration/validation.json) contain current results.\nWhole-library migration remains open; retain capability-sized delivery.\n\n' + source[source.index(marker):]
        path.write_text(source, encoding="utf-8")
    path = RUST / "GLOSSARY.md"
    path.write_text(path.read_text(encoding="utf-8") + '\n- **Concolic input replay**: `ArmContext::set_concrete_variable_value` changes a\n  retained symbolic input and its original physical location. Value/path APIs\n  reevaluate retained graphs; recorded taken metadata and physical output stay\n  tied to the earlier execution until the caller executes or writes again.\n', encoding="utf-8")
    path = RUST / "concolic-plan.md"
    source = path.read_text(encoding="utf-8").replace("Claimed by `codex-concolic-2026-11-26`", "Complete under ADR-129 and `codex-concolic-2026-11-26`")
    path.write_text(source, encoding="utf-8")
    documents = [RUST / name for name in ("MAP.md", "HANDOFF.md", "DECISIONS.md", "GLOSSARY.md", "delivery-plan.md", "semantics-plan.md", "concolic-plan.md", "concolic-unit/CHECKPOINT.md")]
    (AUDIT / "handoff.json").write_text(json.dumps(dict(passed=True, claim="codex-concolic-2026-11-26", state="complete", sha256={p.relative_to(ROOT).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in documents}), indent=2) + "\n")
    print(f"Completed one capability: {count:,} new cases; {total:,} total replay cases")


if __name__ == "__main__":
    main()
