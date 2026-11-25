# Context count-bounded memory disassembly implementation

ADR-101 implements the user-approved [ADR-100 plan](../memory-disassembly-plan.md),
claim `codex-memory-disassembly-2026-11-24`. The library exposes
`ArmContext::disassemble_memory(address, count)` and the matching
`CallbackContext` delegate. Both return `Result<Vec<Instruction>, String>`.

[Validation](../memory-disassembly-integration/validation.json) |
[Preservation](../memory-disassembly-integration/AUDIT.md) |
[Measured map](../memory-disassembly-integration/PORT_MAP.md) |
[Primary-source contracts](../research/memory-disassembly-contracts.md).

## Behavior and integration

The owning Context checks architecture, reserves result capacity, then
checks the current start byte without callbacks. Undefined starts return
the decoded prefix. Otherwise it reads exactly 16 bytes through the existing
captured-address helper, constructs a fresh Instruction, decodes through the
actual owning CPU and copies the result. Branches/returns do not stop this
count loop. Both fetch addresses and the memory cursor wrap as u64, including
ARM32 addresses above 2^32. Zero-PC fallback relabels an instruction without
redirecting the next memory fetch or advancing physical PC.

Each byte callback precedes physical lookup. A callback edit to the temporary
MemoryAccess address cannot redirect that lookup; earlier captured bytes
survive later writes, and later reads see those writes. Missing tail bytes
read zero without becoming defined. Memory callbacks run before ARM32 decoder
selection; a zero-PC callback can subsequently change live Thumb without
changing the selected decoder. Decoder IT state and each callback kind's
sticky suppression survive errors. A later failure returns an error without
a partial result vector while retaining already committed Context changes.

`CallbackContext::clear_memory` now delegates to the existing owner operation.
The native fixture clears memory during fetch callbacks; this small delegate
lets the Rust fixture exercise the same behavior through the scoped API.
It adds no new clearing policy and retains symbolic state like the owner.

The new native corpus exposed an existing ARM32 condition-map error:
native AL inversion remains AL, whereas Rust mapped it to INVALID. One new
match arm fixes the mapping; nineteen previously mismatching scenarios then
match without changing their recordings. The original file is archived and
the source citation is in [scope-adjustment.json](../memory-disassembly-integration/scope-adjustment.json).

No external production dependency or unsafe code is added. Cargo adds only
the new verification package, which reuses existing dependencies. The new
production loop contains no Python, JSON, native observer or second CPU.
PyO3/JSON remain verification transport for exact parsing and native-shaped
ordered output strings. Generated bindings remain tool-owned.

## Approved safe boundaries

Native Instruction copy leaves returned Thumb uninitialized. Its observer
never reads that field and never normalizes a queried value. Every other
defined scalar, the full physical opcode buffer, text/printing and active/
inactive operand payloads remain in the exact comparison. CPU Thumb is
observed. The Rust result uses existing ADR-029 `Instruction::clone`, which
sets copied Thumb false. A binding-free test verifies this safe copy rule;
there is no native equivalence claim for its uninitialized field.

`try_reserve_exact(count)` follows the architecture guard and precedes all
memory checks. Failure returns the approved diagnostic:
`Context::disassemble_memory(): Unable to reserve instruction capacity.`
There is no hard count cap, native allocator-message claim or exhaustion
probe. A Rust-only `usize::MAX` test rejects impossible capacity before
callbacks or memory reads, while unconfigured Context still reports its
architecture error first.

The finite native counts are 0, 1, 2 and 5. Custom callback LEA/size edits,
arbitrary opcodes/metadata, BasicBlock/filter/control-flow-stop overloads,
same-instruction alias mutation, active lifecycle/donor routing, full graph/
destructor lifetimes, ARM execution/IR, solver and LLVM remain separate.
Existing Capstone is a partial fit: Rust 5.0.6 versus oracle 5.0.7. No
arbitrary-opcode or whole-library equivalence is inferred from these tests.

## Validation and timing

Exact diff passes 3,773/3,773 and gate passes 12/12. All four shadow modes
have zero mismatches. The 52 retained adapters freshly match 94,608 cases;
the measured map contains 53 adapters/98,381 cases. Workspace format, locked
offline all-target check, warnings-denied Clippy, 862 tests and debug/release
builds pass. The production normal dependency tree has no Python/PyO3 or
observer packages.

Scenario timing is 201.785 us native versus 111.605 us Rust (1.81x), with a
ship verdict. These measurements include fixture setup, JSON, observations
and bridge costs; they do not establish direct API or application speed.
See [bench.json](../memory-disassembly-integration/bench.json).

## Evidence and reproduction

All 3,773 cases were recorded before production implementation, including
every one of ADR-100's 3,562 frozen inputs. No recording, known-difference
waiver, normalization or tolerance is changed. The original 3,468-scenario
matrix repeats ten times, retaining 84,841 complete defined ordered rows
and checking 684,115 explicit source-derived invariants per pass. Each
scenario has two attempts to expose retry and retained IT/callback state.

The independent model checks guards, byte ordering/capture, sparse memory,
CPU state, callback rules and cursor-versus-PC behavior. Some cursor checks
use successful native decoded sizes; failed Thumb groups check only their
two/four-byte increment boundary. Complete decoded IDs/text/operands, late
decoder errors and hidden IT progression remain unprojected defined native
regressions. The model does not independently implement Capstone.

Fifteen binding-free tests exercise actual owner/scoped methods, capacity,
copy policy, zero/high/wrapping addresses, undefined/partial tails, control
flow continuation, descriptor/mid-fetch writes, memory and PC mode timing,
sticky retry, nested entry, AL IT inversion and clear-after-precheck behavior.
Four adapter tests cover strict parsing, descriptor edits, IT failure/retry
and scoped zero-PC cursor labeling. Another 24 transport traps compare the
native facade and Rust for malformed, duplicate/nonfinite, Unicode and
recursive JSON boundaries.

```powershell
$memoryPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$memoryPythonRoot;$env:PATH"
python rust/memory-disassembly-unit/verify.py
```

Phases: workspace, retained, unit, bench, report. Keep compilation and
DLL-loaded phases separate. The verifier reuses historical mechanics only
in memory under this checkpoint's boundary. Historical verifiers are not
resealed. The frozen native planning DLL must retain its recorded fingerprint;
an environment rebuild requires a separately audited artifact.

Stop after this approved unit. No original source activation or next-unit
work is included. Load rust-anything on continuation; the whole-library
migration remains incomplete.
