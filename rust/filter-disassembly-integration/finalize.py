"""Publish the approved mutable-filter checkpoint after all measured checks pass."""

import json
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]


def read(name):
    """Return an integration evidence object decoded as UTF-8 JSON."""
    return json.loads((HERE / name).read_text(encoding="utf-8-sig"))


def prepend(name, text):
    """Prepend completed-unit notes while retaining the exact historical document body."""
    before = (HERE / "before" / name).read_bytes()
    title, body = before.split(b"\n", 1)
    target = ROOT / name
    assert target.read_bytes().endswith(body), f"Concurrent edit: {name}"
    target.write_bytes(title + b"\n\n" + text.encode("utf-8") +
                      b"\n\nThe following ADR-108 and older notes are historical; ADR-108 approval\n"
                      b"and implementation are complete under ADR-109.\n" + body)


def main():
    """Require actual unit, regression, workspace and timing results before updating documents."""
    unit, retained, workspace = read("unit.json"), read("retained.json"), read("workspace.json")
    assert unit["cases"] == 3718 and unit["frozen_inputs"] == 3507 and unit["gate_checks"] == 12
    assert all(row["mismatches"] == 0 for row in unit["shadows"].values())
    assert retained["adapters"] == 56 and retained["native_cases"] == retained["rust_cases"] == 106090
    assert all(row["passed"] for row in workspace.values()) and workspace["test"]["tests_passed"] == 938
    assert read("gate.json")["passed"]
    diff = read("diff.json")
    assert diff["total"] == diff["passed"] == 3718 and not diff["failed"]
    bench = read("bench.json")
    measurement, = bench["measurements"]
    assert measurement["cases"] == 3718 and measurement["fn"] == "scenario"
    timing = (f"Isolated scenario timing is {measurement['original_ns'] / 1000:.3f} us native\n"
              f"versus {measurement['rust_ns'] / 1000:.3f} us Rust ({measurement['speedup']:.2f}x),\n"
              "including fixture setup, JSON, observations and bridge. No direct API or\n"
              "application-speed improvement is inferred.\nBenchmark verdict: " + bench["verdict"])
    links = """[Checkpoint](filter-disassembly-unit/CHECKPOINT.md) |
[Validation](filter-disassembly-integration/validation.json) |
[Preservation](filter-disassembly-integration/AUDIT.md) |
[Measured map](filter-disassembly-integration/PORT_MAP.md)."""
    heading = """ADR-109 completes the approved ADR-108 mutable-filter memory disassembly
unit (2026-11-25), claim `codex-filter-disassembly-2026-11-25` (done)."""
    behavior = """Owner/scoped disassemble_with_filter(address, Option<&mut F>) passes the
live working vector and actual scoped Context to a stateful filter. Guard
architecture before nullable-filter rejection. Fetch all sixteen captured
bytes, decode, append a clone and advance the independent wrapping cursor,
then invoke filter: true stops, false continues regardless control flow.
Vector edits including zero/full-u32 sizes never change the advanced cursor.
Final block construction copies again without rebasing labels. Both clone
stages follow ADR-029 false Thumb; copied native Thumb is never read.
Top-level working/final-vector reservations use the approved Rust capacity
diagnostic, with no count cap or native exhaustion claim. Errors return no
partial block but retain Context/filter/IT state. Direct filter errors do
not suppress callbacks; errors escaping an ordinary entry leave that kind
sticky, while caught errors allow normal cleanup. Separate nested filtered
calls use the same actual CPU without unsafe or production dependencies."""
    evidence = """All 3,718 recorded cases match, including all 3,507 frozen inputs. Gate
passes 12/12, four shadow modes have zero mismatches, 20 binding-free tests,
three bridge tests and 24 extra transport traps pass. The unchanged native
matrix rechecks 3,423 complete compositions and ten further repeats (34,230
comparisons), retaining 155,597 ordered rows and 341,871 Python assertions/pass.
Python independently models full vector/cursor/polarity/error/live-state
and suppression rules, including 16/0 outer-fetch callbacks per successful
filter. Captured-byte/address checks additionally cover filter3/routes0-2.
Both native paths share decoder/filter/serializers; general buffers, late
incomplete failures and nested decoder/IT outputs remain regression data.

All 56 retained adapters freshly match 106,090 native/Rust cases. The
measured map has 57 adapters/109,808 cases and unchanged recording pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
938 tests and debug/release builds pass."""
    preservation = """The 7,206-file dirty entry boundary retains 7,199 unchanged in-place files
and seven exact before-images. Cargo adds only the verification package;
production stays binding-free with unchanged dependencies. Frozen planning,
prior cases/generated bindings, original C++, source/dependency pins and
historical verifier boundaries retain bytes. No tolerance, waiver or source
activation occurs. An initial recording under the wrong system Python was
rejected and archived as diagnostics; the accepted isolated-Python recording
was sealed before production edits and remains unchanged."""
    reproduce = """Use filter-disassembly-unit/verify.py with isolated Python 3.14.6 as in
the checkpoint. Phases are workspace, retained, unit, bench and report.
Keep compilation and DLL-loaded verification separate. Ordinary reproduction
runs fresh build/diff/gate. Native/tool rebuilds need separately audited
artifacts; do not reseal old verifiers or receipts."""
    next_step = """Stop at this completed approved unit; no next-unit work has started.
Suspended-vector/same-active-filter aliases, active CPU lifecycle/donor
routing, arbitrary registered-callback opcode/LEA/size edits, full graph/
destructor lifetimes, arbitrary opcodes, ARM execution/IR, solver and LLVM
remain separate. Load rust-anything next; whole-library migration is incomplete."""
    common = "\n\n".join((heading, links, behavior, evidence, timing, preservation))
    prepend("rust/MAP.md", common + "\n\n" + """| Current bounded unit | State | Next action |
| --- | --- | --- |
| Mutable-filter memory disassembly | Done, ADR-109 | Stop; later units require separate plans |""" + "\n\n" + next_step)
    prepend("rust/HANDOFF.md", "\n\n".join((common, reproduce, next_step)))
    before = (HERE / "before/rust/DECISIONS.md").read_bytes()
    path = ROOT / "rust/DECISIONS.md"
    assert path.read_bytes() == before, "Concurrent decision edit or repeated finalization."
    adr = "\n\n".join(("""## ADR-109: Implement mutable-filter memory disassembly

Status: accepted and implemented (2026-11-25).

Context: The user explicitly approved ADR-108's concrete unit and nullable-
filter, double-copy and fallible-capacity boundaries.""", "Decision: " + behavior,
        "Evidence: " + evidence, timing, links, "Preservation: " + preservation,
        "Consequences: " + next_step))
    path.write_bytes(before + b"\n\n" + adr.encode("utf-8") + b"\n")
    before = (HERE / "before/rust/GLOSSARY.md").read_bytes()
    path = ROOT / "rust/GLOSSARY.md"
    assert path.read_bytes() == before
    path.write_bytes(before + b"| Mutable-filter memory block | Append decoded copy, advance original cursor, then invoke a live-vector filter; true stops, final block copies again | `ArmContext::disassemble_with_filter` and scoped `CallbackContext::disassemble_with_filter`, ADR-109; nullable precedence, both clone(false) boundaries and retained Context/IT/suppression rules |\n")
    checkpoint = "\n\n".join(("# Mutable-filter memory disassembly checkpoint", heading,
        "[Approved plan](../filter-disassembly-plan.md) |\n"
        "[Primary-source research](../research/filter-disassembly-contracts.md) |\n"
        "[Validation](../filter-disassembly-integration/validation.json) |\n"
        "[Preservation](../filter-disassembly-integration/AUDIT.md) |\n"
        "[Measured map](../filter-disassembly-integration/PORT_MAP.md).",
        behavior, evidence, timing, preservation,
        """```powershell
$filterDecodePythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$filterDecodePythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$filterDecodePythonRoot/python.exe"
& "$filterDecodePythonRoot/python.exe" rust/filter-disassembly-unit/verify.py
```""", reproduce,
        "Gate scans the catching adapter; native core/filter errors are also reached\n"
        "by frozen cases and direct tests. Locked offline workspace checks validate\n"
        "the root Cargo.lock despite the unit-local gate warning. Rust raw Vec edits\n"
        "keep approved move/allocation behavior; exact native capacities/undefined\n"
        "Thumb and arbitrary graph/destructor lifetimes are outside this comparison.", next_step))
    (ROOT / "rust/filter-disassembly-unit/CHECKPOINT.md").write_text(checkpoint + "\n", encoding="utf-8", newline="\n")
    print(timing, flush=True)


if __name__ == "__main__":
    main()
