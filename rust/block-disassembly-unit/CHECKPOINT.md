# Context in-place BasicBlock disassembly checkpoint

ADR-105 implements the approved ADR-104 concrete unit and explicit boundaries
(2026-11-25), claim `codex-block-disassembly-2026-11-25` (done).
[Approved plan](../block-disassembly-plan.md) |
[Primary-source contracts](../research/block-disassembly-contracts.md) |
[Validation](../block-disassembly-integration/validation.json) |
[Preservation](../block-disassembly-integration/AUDIT.md) |
[Measured map](../block-disassembly-integration/PORT_MAP.md).

## Production change

The shared binding-free Context exposes
`ArmContext::disassemble_block(&mut BasicBlock, u64) -> Result<(), String>`
and the same scoped `CallbackContext` method. Architecture validation runs
before an empty block. Each live element receives the caller cursor, uses
the actual existing CPU/decoder, and contributes its decoded size to the
local wrapping u64 cursor. Explicit zero represents the native default.

PC fallback changes only the current instruction label: a four-byte decode
at cursor zero with PC 0x4000 leaves the next cursor at 4. It does not advance
physical PC. Branches and returns do not stop this overload, and it never
fetches opcodes from concrete memory. Existing addresses are overwritten in
place without replacing slots or cloning a block/Context.

Errors retain prior successful writes, the failing cursor and incremental
decoder updates, untouched suffixes, CPU IT/mode/PC state and callback
effects/suppression. Retry starts from the new caller cursor while retaining
that state. Existing effects, graph owners, opcode tails and initialized
Thumb survive according to the single-instruction contract. ARM32 selects
its first decoder before PC callbacks; later elements use remaining live mode.

The existing safe oversized-metadata guard runs only when an element is
visited, after its cursor assignment. Whole-block prevalidation would change
the accepted partial-mutation order. Native overreads are never probes.
Native queried Thumb belongs only to live slots initialized after vector
growth. Rust's copied-false policy does not clear existing in-place values.

Scoped callbacks can decode separate local blocks. Same suspended block/
element alias mutation, active lifecycle/donor routing, custom callback
opcode/LEA/size edits, arbitrary opcodes/graphs, allocator exhaustion and
full graph/destructor lifetime equivalence remain outside this bounded unit.
The normal production dependency tree remains binding-free; no production
crate, dependency or unsafe code was added.

## Measured validation

All 1,688 pre-implementation recorded cases match exactly, including all
1,477 frozen ADR-104 inputs. Gate passes 12/12. Four shadow modes (old,
shadow, new and original override) match every case with zero mismatches.
Twenty-four additional JSON traps match without changing the recordings.
[Unit results](../block-disassembly-integration/unit.json) |
[Actual gate output](../block-disassembly-integration/gate.json).

Sixteen binding-free tests cover architecture/empty precedence, explicit
zero and discontiguous addresses, decoded-size advancement, u64 wrap and
ARM32 high addresses, branch/return continuation without memory fetch,
first/later errors and untouched suffixes, per-visited size safety, live
slot/graph identity and Thumb, direct/scoped sticky PC failure, register
suppression, changing live mode, cross-call IT/nested-IT failures and shared
hidden state in nested separate blocks. Two bridge tests cover strict Python
JSON typing/duplicate keys and complete callback-error/retry observations.

The unchanged native matrix checks 1,383 scenarios, complete single-decoder
compositions and ten additional repeats (13,830 exact comparisons), retaining
36,213 ordered rows and 101,766 explicit Python source-derived checks/pass.
Both native paths use the same CPU decoder. Complete decoded operands/IDs/
text, late failures and hidden IT effects remain native regression evidence,
not an independently implemented decoder. No final row is masked or projected.

All 54 retained adapters freshly match 99,812 native/Rust cases. The measured
map has 55 adapters/101,500 cases and unchanged recording source pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
894 tests and debug/release builds pass. Root Cargo.lock is checked there
despite the gate's unit-local lockfile warning. The gate scans a catching
adapter; direct tests and frozen cases also reach exact core error paths.

The isolated scenario benchmark is 686.954 us native versus 582.097 us
Rust (1.18x), with a ship verdict. It ran after replay finished and includes
fixture setup, JSON, observations and bridge costs. No direct API or
application-speed improvement is inferred.
[Benchmark](../block-disassembly-integration/bench.json).

## Preservation and reproduction

The initial 6,922-file dirty boundary is preserved through 6,915 unchanged
files and seven exact before-images. Cargo adds only this verification
package and workspace membership, reusing current dependencies. Frozen
planning, prior recordings/generated bindings, source/dependency pins,
original C++ and historical verifier boundaries retain bytes. No tolerance,
waiver or source activation occurs.

```powershell
$blockDecodePythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$blockDecodePythonRoot;$env:PATH"
& "$blockDecodePythonRoot/python.exe" rust/block-disassembly-unit/verify.py
```

Use isolated Python 3.14.6. Phases are workspace, retained, unit, bench and
report. Keep compilation and DLL-loaded phases separate. The first unit
verification reused actual already passing diff/gate output with exact
compiled-source fingerprints; ordinary reproduction runs fresh checks.
Generated files retain byte receipts, distinct from runtime caches. Do not
reseal historical verifiers or rebuild a pinned observer without a separately
audited artifact.

Stop at this completed unit. Load rust-anything on continuation. Memory
disassembly with control-flow stop and then mutable filtering require their
own plans; ARM execution/IR, solver and LLVM remain separate. The whole
ARM32/AArch64 library migration remains incomplete.
