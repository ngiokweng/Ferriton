# Context memory disassembly through control flow checkpoint

ADR-107 implements the approved ADR-106 unit and explicit boundaries
(2026-11-25), claim `codex-control-flow-disassembly-2026-11-25`.
[Approved plan](../control-flow-disassembly-plan.md) |
[Primary-source contracts](../research/control-flow-disassembly-contracts.md) |
[Validation](../control-flow-disassembly-integration/validation.json) |
[Preservation](../control-flow-disassembly-integration/AUDIT.md) |
[Measured map](../control-flow-disassembly-integration/PORT_MAP.md).

## Production behavior

The binding-free Context exposes
`ArmContext::disassemble_until_control_flow(u64) -> Result<BasicBlock, String>`
and the same scoped CallbackContext method. Architecture validation runs
before even an undefined start. Each defined cursor fetches all sixteen
bytes, decodes through the actual current CPU, appends a clone without label
rebasing and wrapping-adds decoded size to the original cursor. The result
includes the first control-flow instruction and performs no later fetch.
An undefined next start returns the completed prefix; no count cap is added.

Stop checks control flow, including control-flow-only return instructions.
It does not follow branch targets, execute instructions or test condition
flags. A two-byte terminal Thumb instruction still fetches all sixteen
bytes before the stop decision. Missing tail bytes read zero without
defining memory. Callback patches/clears take effect at each byte's captured
physical lookup; descriptor edits do not redirect that lookup.

Memory cursor, instruction label and physical PC remain separate. At cursor
zero the instruction may receive its PC-fallback label, but the next cursor
remains zero plus decoded size. BasicBlock::add is deliberately avoided
because it would rebase later labels. Explicit u64 wrapping and ARM32 high
memory addresses retain the existing memory decoder contract.

Fetch/decode errors return no partial block and retain committed memory,
PC/live mode, callback suppression, nested state and hidden IT progression.
Successful control-flow stop also preserves remaining pending IT. Owner and
scoped calls share the actual CPU and each callback kind's suppression.

Native copied Thumb is undefined and never queried. Returned Rust copies
follow ADR-029 false Thumb, verified directly without native equivalence for
that field. Result growth uses try_reserve(1) after successful decode and
before append, returning the approved Rust capacity diagnostic. Internal
clone allocations retain standard behavior; native exhaustion/message,
capacity/allocation-count and nontermination equivalence are not claimed.

Mutable user filters, suspended internal-result/current-instruction alias
mutation, active CPU lifecycle/donor replacement, custom callback opcode/
LEA/size edits, arbitrary opcode families/graphs and full destructor lifetimes
remain outside this bounded unit. No production dependency or unsafe is added.

## Validation evidence

All 4,590 cases were recorded before production edits, including all 4,379
frozen ADR-106 inputs. Exact diff passes 4,590/4,590 and gate 12/12.
Four shadow modes and
24 additional transport traps are retained in
[unit.json](../control-flow-disassembly-integration/unit.json),
[diff.json](../control-flow-disassembly-integration/diff.json) and
[gate.json](../control-flow-disassembly-integration/gate.json).

The unchanged native matrix checks 4,306 complete source-derived compositions
and ten further repeats (43,060 comparisons), preserving 215,104 complete
ordered rows and 436,777 Python source-derived assertions/pass. Both native
paths share the CPU decoder. Python successful-result cursor/fetch/stop/block
rules, observed callback sequencing and live/sparse/retry state supplement
that comparison. Captured-buffer/termination checks apply to successful
outer results; callback counts are conditional on observed callbacks. Full
dispatch, decoded fields, late failures and hidden IT probes remain native
regression observations as in ADR-106 MODEL-REVIEW.md. No row is projected.

Eighteen binding-free tests cover the public owner/scoped contracts, and three bridge
tests cover strict Python JSON types/duplicates, a control-flow-only return's
complete fetch/block display, and zero-PC labels without rebasing. Gate scans
the catching adapter; direct tests and frozen inputs reach native core errors.

All 55 retained adapters freshly match 101,500 native/Rust cases. The
measured map has 56 adapters/106,090 cases with unchanged recording pins.
Workspace fmt/check/Clippy, 915 tests and debug/release builds pass.

Isolated scenario timing is 323.130 us native
versus 204.473 us Rust (1.58x),
including fixture setup, JSON, observations and bridge. No direct API or
application-speed improvement is inferred.
Benchmark verdict: Ship it: every function is faster in Rust, call included.

Fresh retained replays, complete workspace results and the isolated
bridge-inclusive scenario benchmark are retained in
[retained.json](../control-flow-disassembly-integration/retained.json),
[workspace.json](../control-flow-disassembly-integration/workspace.json) and
[bench.json](../control-flow-disassembly-integration/bench.json).
Timing includes fixture setup, JSON, observations and the bridge. It does
not establish direct API or application-speed improvement. Root Cargo.lock
is validated by locked offline workspace checks despite the gate's unit-local
lockfile warning.

## Preservation and reproduction

The 7,063-file dirty entry boundary retains 7,056 unchanged files and seven
exact before-images. Cargo adds only this verification package and membership
with current dependencies. Frozen planning, prior recordings/bindings,
source/dependency pins, original C++ and historical verifier boundaries retain
bytes. No tolerance, known difference, waiver or source activation occurs.

```powershell
$stopDecodePythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$stopDecodePythonRoot;$env:PATH"
& "$stopDecodePythonRoot/python.exe" rust/control-flow-disassembly-unit/verify.py
```

Use isolated Python 3.14.6. Phases are workspace, retained, unit, bench and
report. Keep builds and DLL-loaded verification in separate processes.
The first completed unit verification reused actual passing diff/gate output
with exact compiled-source fingerprints after correcting only its shadow
switch check. Ordinary reproduction runs fresh build/diff/gate. Recorded/generated byte
receipts remain separate from runtime caches. Native observer or audited
tool changes require separately audited artifacts; never reseal old verifiers.

Stop at this approved unit. Load rust-anything on continuation; the mutable
memory-filter overload needs its own native plan. ARM execution/IR, solver,
LLVM and full graph/destructor lifetimes remain separate. Whole-library
migration remains incomplete.
