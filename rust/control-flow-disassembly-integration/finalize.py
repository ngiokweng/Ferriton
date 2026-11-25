"""Publish the completed single-unit checkpoint only after measured validation passes."""

import json
from pathlib import Path


HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def read(name):
    """Return an integration evidence object from UTF-8 JSON."""
    return json.loads((HERE / name).read_text(encoding="utf-8-sig"))


def prepend(name, text):
    """Prepend current notes while preserving the exact historical document body."""
    before = (HERE / "before" / name).read_bytes()
    title, body = before.split(b"\n", 1)
    target = ROOT / name
    assert target.read_bytes().endswith(body), f"Unexpected concurrent edit: {name}"
    target.write_bytes(title + b"\n\n" + text.encode("utf-8") + b"\n\n" +
                       b"The following ADR-106 and older notes are historical; ADR-106 approval\n"
                       b"and implementation are complete under ADR-107.\n" + body)


def main():
    """Require actual unit/workspace/retained/benchmark results and update migration documents."""
    unit, retained, workspace = read("unit.json"), read("retained.json"), read("workspace.json")
    assert unit["cases"] == 4590 and unit["gate_checks"] == 12
    assert all(row["mismatches"] == 0 for row in unit["shadows"].values())
    assert retained["adapters"] == 55 and retained["native_cases"] == retained["rust_cases"] == 101500
    assert all(row["passed"] for row in workspace.values()) and workspace["test"]["tests_passed"] == 915
    assert read("gate.json")["passed"]
    diff = read("diff.json")
    assert diff["total"] == diff["passed"] == 4590 and not diff["failed"]
    bench = read("bench.json")
    measurement, = bench["measurements"]
    assert measurement["cases"] == 4590 and measurement["fn"] == "scenario"
    timing = (f"Isolated scenario timing is {measurement['original_ns'] / 1000:.3f} us native\n"
              f"versus {measurement['rust_ns'] / 1000:.3f} us Rust ({measurement['speedup']:.2f}x),\n"
              "including fixture setup, JSON, observations and bridge. No direct API or\n"
              "application-speed improvement is inferred.")
    links = """[Checkpoint](control-flow-disassembly-unit/CHECKPOINT.md) |
[Validation](control-flow-disassembly-integration/validation.json) |
[Preservation](control-flow-disassembly-integration/AUDIT.md) |
[Measured map](control-flow-disassembly-integration/PORT_MAP.md)."""
    behavior = """Owner/scoped disassemble_until_control_flow(u64) returns a BasicBlock after
including the first control-flow instruction. Guard architecture before
undefined starts, fetch all sixteen bytes, decode using the actual CPU,
append cloned values without label rebasing and advance the original wrapping
u64 cursor. Do not derive it from PC-fallback labels or use BasicBlock::add.
Errors return no partial block but retain Context/memory/callback/IT state;
successful stop also retains pending IT. No instruction executes or target
is followed. Native copied Thumb is never read; Rust uses ADR-029 false.
Fallible one-slot growth follows decode and precedes append, with the
approved Rust capacity error, no hard cap and no native exhaustion claim."""
    evidence = """All 4,590 recorded cases match, including all 4,379 frozen inputs. Gate
passes 12/12, four shadow modes have zero mismatches, 18 binding-free tests,
three bridge tests and 24 extra transport traps pass. The unchanged native
matrix rechecks 4,306 complete compositions and ten further repeats (43,060
comparisons), retaining 215,104 ordered rows and 436,777 Python assertions/pass.
Both native paths share the decoder; full dispatch, decoded fields, late
failures and hidden IT remain regression evidence. Python captured-buffer/
termination checks apply to successful results and callback counts depend
on observed callbacks, as specified in ADR-106 MODEL-REVIEW.md.

All 55 retained adapters freshly match 101,500 native/Rust cases. The measured
map has 56 adapters/106,090 cases and unchanged recording source pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
915 tests and debug/release builds pass."""
    preservation = """The 7,063-file dirty entry boundary retains 7,056 unchanged in-place files
and seven exact before-images. Cargo adds only the verification package;
production stays binding-free with unchanged dependencies. Frozen planning,
prior cases/generated bindings, original C++, source/dependency pins and
historical verifier boundaries retain bytes. No tolerance, waiver or source
activation occurs."""
    next_step = """Stop at this completed approved unit; no next-unit work has started.
The mutable memory-filter overload needs a separate native plan. Suspended
result/current-instruction alias mutation, active lifecycle/donor routing,
custom callback opcode/LEA/size edits, full graph/destructor lifetimes,
arbitrary opcodes, ARM execution/IR, solver and LLVM remain separate.
Load rust-anything next; whole-library migration remains incomplete."""
    heading = """ADR-107 completes the approved ADR-106 memory disassembly through control
flow unit (2026-11-25), claim
`codex-control-flow-disassembly-2026-11-25` (done)."""
    map_note = "\n\n".join((heading, links, behavior, evidence, timing, preservation,
        """| Current bounded unit | State | Next action |
| --- | --- | --- |
| Memory disassembly stopping after control flow | Done, ADR-107 | Stop; the mutable-filter overload requires its own plan |""", next_step))
    prepend("rust/MAP.md", map_note)
    reproduce = """Use control-flow-disassembly-unit/verify.py with isolated Python 3.14.6 as
in the checkpoint. Phases are workspace, retained, unit, bench and report.
Keep compilation and DLL-loaded verification separate. The first completed
unit proof reused actual passing diff/gate output with compiled-source
fingerprints; ordinary reproduction runs fresh build/diff/gate. Native/tool
rebuilds require separately audited artifacts. Do not reseal old verifiers."""
    prepend("rust/HANDOFF.md", "\n\n".join((heading, links, behavior, evidence, timing,
                                             preservation, reproduce, next_step)))
    decisions = ROOT / "rust/DECISIONS.md"
    before = (HERE / "before/rust/DECISIONS.md").read_bytes()
    assert decisions.read_bytes() == before, "Unexpected concurrent decision edit or duplicate finalization."
    adr = "\n\n".join(("""## ADR-107: Implement memory disassembly stopping after control flow

Status: accepted and implemented (2026-11-25).

Context: The user explicitly approved ADR-106's concrete plan and safe
copy/capacity boundaries. The claim is complete for this one bounded unit.""",
        "Decision: " + behavior, "Evidence: " + evidence, timing,
        "Benchmark verdict: " + bench["verdict"], links, "Preservation: " + preservation,
        "Consequences: " + next_step))
    decisions.write_bytes(before + b"\n\n" + adr.encode("utf-8") + b"\n")
    checkpoint = ROOT / "rust/control-flow-disassembly-unit/CHECKPOINT.md"
    content = checkpoint.read_text(encoding="utf-8")
    measured = ("All 55 retained adapters freshly match 101,500 native/Rust cases. The\n"
        "measured map has 56 adapters/106,090 cases with unchanged recording pins.\n"
        "Workspace fmt/check/Clippy, 915 tests and debug/release builds pass.\n\n" + timing +
        "\nBenchmark verdict: " + bench["verdict"] + "\n\n")
    content = content.replace("Fresh retained replays, complete workspace results and the isolated", measured +
                              "Fresh retained replays, complete workspace results and the isolated", 1)
    content = content.replace("frozen ADR-106 inputs. Exact diff and gate results, four shadow modes and",
                              "frozen ADR-106 inputs. Exact diff passes 4,590/4,590 and gate 12/12.\nFour shadow modes and")
    checkpoint.write_text(content, encoding="utf-8", newline="\n")
    print(timing + "\n" + bench["verdict"])


if __name__ == "__main__":
    main()
