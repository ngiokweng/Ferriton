"""Write the completed documentation from successful implementation measurements."""

import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
UNIT = ROOT / "rust/instruction-memory-write-unit"


def read(name):
    """Read a measured JSON result from this implementation's evidence directory."""
    return json.loads((HERE / name).read_text(encoding="utf-8"))


def main():
    """Finalize ADR-063 and the current map/handoff only after every required check passes."""
    unit, retained, gates, workspace, bench = map(read, ("unit.json", "retained.json", "gates.json", "workspace.json", "bench.json"))
    assert unit["cases"] == 1641 and unit["gate_checks"] == 12
    assert all(mode["passed"] == 1641 and mode["mismatches"] == 0 for mode in unit["shadows"].values())
    assert retained["adapters"] == 33 and retained["rust_cases"] == retained["native_cases"] == 41700
    assert len(gates) == 33 and all(row == {"passed": True, "checks": 12} for row in gates.values())
    assert all(row["passed"] for row in workspace.values())
    assert workspace["test"]["tests_passed"] == 647
    measurement, = bench["measurements"]
    assert measurement["cases"] == 1641
    timing = (f'The bridge-inclusive fixture benchmark is {measurement["original_ns"] / 1000:.2f} us native '
              f'versus {measurement["rust_ns"] / 1000:.2f} us Rust, {measurement["speedup"]:.2f}x.\n'
              'It measures serialized characterization calls, transport and printing; it\n'
              'does not measure ARM instruction execution or whole-application speed.\n'
              f'Tool verdict: {bench["verdict"]}\n')
    stats = ("All 1,641 new cases match exactly, including all 1,430 frozen inputs.\n"
             "Four shadow modes each match 1,641 calls with zero mismatches; the new and\n"
             "all 33 retained gates pass 12/12. All 41,700 retained cases freshly match\n"
             "native code and rebuilt Rust. The measured map contains 34 adapters and\n"
             "43,341 exact cases. Workspace formatting, locked offline all-target check,\n"
             "Clippy with warnings denied, 647 tests, debug modules and release build pass.\n")
    checkpoint = UNIT / "CHECKPOINT.md"
    text = checkpoint.read_text(encoding="utf-8")
    assert "The bridge-inclusive fixture benchmark is" not in text
    text = text.replace("Current checkpoint measurements", stats + "\n" + timing + "\nCurrent checkpoint measurements")
    checkpoint.write_text(text, encoding="utf-8", newline="\n")
    with (HERE / "AUDIT.md").open("a", encoding="utf-8", newline="\n") as output:
        output.write("\n" + stats + "\n" + timing)

    adr = '''
## ADR-063: Implement instruction memory creation and complete operand dispatch

Status: accepted and implemented (2026-11-23), claim
`codex-instruction-memory-write-2026-11-23`.

Context: The user approved the [ADR-062 concrete plan](instruction-memory-write-plan.md).

Decision: Extend the existing binding-free registry, ARM Context and scoped
callback view with shared descending byte/array preparation, aligned exclusions,
sequential implicit reads, exact store publication, captured raw writes, final
original-store allocation and live-ID attachment. Complete OperandWrapper
dispatch by reusing this memory path and ADR-061 register creation. Preserve
native immediate/default-register errors and missing-engine precedence.
Callbacks retain shared instruction access, nested allocations, owner/source
mutation, current metadata, taint and partial failure state.

Implementation detail: Existing scalar CPU traits only represented standard
byte widths. Add `MemoryState::write_concrete_memory_operand` so both real ARM
CPUs can validate public bit metadata independently of physical byte size.
This supports three-byte and non-byte-aligned public ranges while retaining
late validation and captured-value writes. Existing scalar APIs remain
available; no production crate/dependency, alternate evaluator or unsafe code
was added. [Implementation](instruction-memory-write-unit/CHECKPOINT.md) |
[Preservation audit](instruction-memory-write-integration/AUDIT.md).

'''
    adr += stats + "\n" + timing + '''
The unchanged native observer repeats 1,276 scenarios ten times. Its finite
model checks 126,198 independent assertions across 73,662 semantic rows per
pass, with 45,720 exact printer rows. Only explicit model assertions are
independently derived; printers and other observed fields remain native
regression evidence. No recording, known-difference exception or tolerance was
changed. [Validation](instruction-memory-write-unit/validation.json).

Preservation: 2,575 prior files and twelve exact before-images preserve the
initial 2,587-file boundary, dirty work, native plans, observers, recordings,
generated bindings and old verifiers. Four scalar-boundary sources were
archived against their initial hashes before editing without rebaselining.
All 39 source-lock entries remain checked. The workspace/lockfile add only
the new verification package; prior dependency entries and production
dependency manifests remain unchanged.

Consequences: Stop at this implementation checkpoint. Source activation,
segment arithmetic, simplification/other symbolic callbacks, callback-list or
lifecycle mutation during dispatch, arbitrary external operand mutation,
ARM execution/IR, solver and LLVM remain separate. ADR-062's native undefined
behavior exclusions and ADR-029's equivalent-key pointer-order boundary remain
in force. Rust instruction borrow conflicts return explicit errors. Finite
witnesses and fixture timing do not prove complete API/application equivalence.
'''
    decisions = ROOT / "rust/DECISIONS.md"
    assert "## ADR-063:" not in decisions.read_text(encoding="utf-8")
    with decisions.open("a", encoding="utf-8", newline="\n") as output:
        output.write(adr)

    current = '''Claim `codex-instruction-memory-write-2026-11-23` completes the approved
ADR-062 instruction-associated memory creation and complete OperandWrapper
dispatch unit under ADR-063. [Implementation](instruction-memory-write-unit/CHECKPOINT.md) |
[Validation](instruction-memory-write-unit/validation.json) |
[Preservation audit](instruction-memory-write-integration/AUDIT.md).

''' + stats + "\n" + timing + '''
The boundary preserves 2,575 prior files, twelve exact before-images and all
39 source-lock entries. Existing dirty work and all frozen evidence remain
preserved. No source activation or subsequent unit was performed. Stop at this
implementation checkpoint.

'''
    path = ROOT / "rust/MAP.md"
    text = path.read_text(encoding="utf-8")
    start = text.index("Claim `codex-instruction-memory-write-2026-11-23`")
    end = text.index("Claim `codex-instruction-memory-write-plan-2026-11-23`", start)
    text = text[:start] + current + text[end:]
    start = text.index("Claim `codex-instruction-memory-write-plan-2026-11-23`")
    end = text.index("Claim `codex-instruction-expression-2026-11-23`", start)
    text = text[:start] + ("Historical claim `codex-instruction-memory-write-plan-2026-11-23` completed\n"
                           "the [frozen ADR-062 plan](instruction-memory-write-plan.md), now implemented above.\n\n") + text[end:]
    text = text.replace("Approve this single concrete unit before bridge generation or implementation. |",
                        "Approved and implemented under ADR-063; frozen planning evidence preserved. |")
    marker = "| ARM instruction semantics / IR integration |"
    row = ("| Instruction-associated memory creation and OperandWrapper dispatch implementation | Done (2026-11-23), ADR-063; claim `codex-instruction-memory-write-2026-11-23` completed | "
           "[Implementation](instruction-memory-write-unit/CHECKPOINT.md), [validation](instruction-memory-write-unit/validation.json): 1,641 exact cases, four shadow modes, all 34 gates 12/12, 41,700 retained native/Rust cases and 647 tests; "
           f'fixture benchmark {measurement["speedup"]:.2f}x | Stop at this implementation checkpoint. |\n')
    text = text.replace(marker, row + marker, 1)
    text = text.replace("All 33 Python characterization adapters have exact recorded Rust ports,\nwith 41,700 recorded cases in total.\n[Current measured adapter map](instruction-expression-integration/PORT_MAP.md);",
                        "All 34 Python characterization adapters have exact recorded Rust ports,\nwith 43,341 recorded cases in total.\n[Current measured adapter map](instruction-memory-write-integration/PORT_MAP.md);")
    text = text[:text.index("## Next continuation")] + '''## Next continuation

ADR-063 completes the approved memory creation/operand dispatch unit. Stop at
this implementation checkpoint. Preserve the new implementation boundary,
all frozen evidence and existing dirty work. The next bounded unit needs its
own plan and go-ahead; segment arithmetic, simplification/other symbolic
callbacks, callback-list/lifecycle mutation and ARM execution remain separate.
Solver and LLVM capability decisions stay open. Source activation needs its
own go-ahead. Current reproduction and evidence are linked in the [handoff](HANDOFF.md).
Load rust-anything before continuing.
'''
    path.write_text(text, encoding="utf-8", newline="\n")

    handoff = '''ADR-063 completes the approved instruction-associated memory creation and
complete OperandWrapper dispatch unit, claim `codex-instruction-memory-write-2026-11-23`.
[Implementation](instruction-memory-write-unit/CHECKPOINT.md) |
[Validation](instruction-memory-write-unit/validation.json) |
[Preservation audit](instruction-memory-write-integration/AUDIT.md).

''' + stats + "\n" + timing + '''
Production shares the existing registry preparation/finish stages, raw Context
writes and callback dispatcher. The operand-aware MemoryState boundary on both
real ARM CPUs preserves safe custom bit ranges and late validation. Callback
mutation, exact owners, current metadata, nested attachment and partial failures
survive. The unchanged observer repeats 1,276 scenarios ten times, with 126,198
independent invariant assertions, 73,662 semantic rows and 45,720 exact printer
rows per pass. Read the checkpoint for finite-model and pointer-order limits.

The implementation boundary preserves 2,575 prior files, twelve approved
before-images and all 39 source-lock entries. Generated wrappers/recordings,
frozen native plans and existing dirty work remain preserved. The root
workspace/lockfile add only this bridge; production dependencies are unchanged.
Reproduce with `python rust/instruction-memory-write-unit/verify.py` using the
isolated Python 3.14.6 PATH setup in CHECKPOINT.md. Parts are workspace, retained,
unit, gates, bench and report. Older verifiers retain historical boundaries;
do not rewrite them to accept later implementation or documentation.

Stop at this implementation checkpoint. No source activation or subsequent
unit was performed. Segment arithmetic, simplification/other symbolic callbacks,
callback-list/lifecycle mutation, arbitrary external operand mutation during
dispatch, ARM execution/IR, solver and LLVM remain separate. The next bounded
unit needs its own concrete plan and go-ahead. Load rust-anything on continuation.

'''
    path = ROOT / "rust/HANDOFF.md"
    text = path.read_text(encoding="utf-8")
    marker = "The following ADR-062 notes describe the preceding frozen planning checkpoint."
    path.write_text("# Handoff\n\n" + handoff + text[text.index(marker):], encoding="utf-8", newline="\n")
    print("Wrote measured ADR-063, map, handoff, checkpoint and audit documentation.")


if __name__ == "__main__":
    main()
