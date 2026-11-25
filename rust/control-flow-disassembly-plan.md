# Context memory disassembly stopping after control flow

ADR-106 is native planning only (2026-11-25), claim
`codex-control-flow-disassembly-plan-2026-11-25` (planning complete).
The user requested continuation after completed ADR-105. This concrete
implementation unit and its explicit boundaries require approval before
bridge generation, rust-anything recording or production edits.
The whole-library ARM32/AArch64 migration remains incomplete.

[Primary-source contracts](research/control-flow-disassembly-contracts.md) |
[Native results](control-flow-disassembly-planning/native-results.json) |
[Validation](control-flow-disassembly-planning/validation.json) |
[Frozen inputs](control-flow-disassembly-planning/inputs.jsonl) |
[Retained map](control-flow-disassembly-planning/PORT_MAP.md).

## Proposed order and first unit

| Wave | Unit | Dependency and state |
| --- | --- | --- |
| 0 | Memory disassembly stopping after control flow | Proposed first implementation; verified memory reads, single-instruction decoding and BasicBlock already exist |
| 1 | Memory disassembly with a mutable filter | Separate later plan; user filter, vector mutation and reentry still need characterization |

Wave 0 implements only native `Context::disassembly(uint64 address)`,
returning a BasicBlock. Add these documented owning and scoped methods to
`rust/arm-context-core/src/lib.rs`:

```rust
pub fn disassemble_until_control_flow(
    &mut self,
    address: u64,
) -> Result<BasicBlock, String>
```

The scoped CallbackContext delegates to the same owner. Use the actual
current CPU and callback state, the existing captured-address byte-read
helper, Instruction::at, in-place disassemble, and BasicBlock live storage.
The count-bounded and caller-supplied-block APIs retain their distinct
contracts. No new external production dependency or unsafe is proposed.

Propose a dedicated adapter at `rust/reference/control_flow_disassembly.py`,
a verification crate at `rust/control-flow-disassembly-unit`, evidence under
`rust/control-flow-disassembly-integration`, and binding-free tests at
`rust/arm-context-core/tests/control_flow_disassembly.rs`. The verification
package is the only proposed Cargo addition. Generated bindings remain
tool-owned; implement the bridge port only in its `src/port.rs`.

## Defined behavior and exact operation order

Check architecture first, including when the starting byte is undefined.
An unconfigured Context returns exactly
`Context::checkArchitecture(): You must define an architecture.` before any
memory read or callback. A configured undefined start returns an empty
BasicBlock, with no fetch, decoder invocation or PC callback.

For each defined cursor, fetch all 16 consecutive bytes using wrapping u64
addresses, construct a fresh instruction at the cursor, decode with the
current CPU, append a copy without address rebasing, wrapping-add decoded
size to the original cursor, then test the copied instruction's
`is_control_flow()`. Include the first control-flow instruction in the
result and fetch no later instruction. The condition is control flow, not
branch alone: native AArch64 RET and Thumb POP PC cover that distinction.
Do not execute instructions, follow branch targets or test condition flags
to decide whether to stop. Reaching an undefined next start returns the
successfully accumulated prefix.

The terminal instruction still causes the entire 16-byte fetch. Callbacks
for bytes beyond its decoded size therefore run before the stop decision.
Only the start byte is required to be defined; missing later bytes read as
zero without defining memory. A callback can clear/patch the current or
future bytes; each byte's value is captured after that byte's callback.
A later callback cannot rewrite bytes already captured. Do not recheck the
current start after callbacks or prefetch a later instruction.

Reuse `read_concretization_byte`: native temporary MemoryAccess descriptor
edits do not redirect the captured-address lookup. Preserve callback order,
mid-fetch edits, sparse memory and live mode/PC mutations. Fetch callbacks
can change Thumb before handle selection; a later zero-label PC callback
runs after native ARM/Thumb handle selection. Existing incremental decoder
behavior already models that distinction.

Memory cursor, instruction label and physical PC remain separate. Cursor
zero fetches from memory zero; decode may label that instruction using PC.
Advance the original cursor by decoded size, not the label's next address.
For example PC 0x4000 and cursor zero with a four-byte decode produce labels
0x4000 then 4. Preserve u64 wrapping and ARM32 cursors above the u32 range.
The loop does not automatically advance physical PC.

On a fetch or decode error, return an error without a partial result block.
Keep all committed Context, memory, callback-suppression, mode/PC and hidden
IT changes. A failed later fetch retains prior successful decoding effects.
Retry uses the caller address with the current owner state. Separate local
nested decodes share that owner and each callback kind's existing recursion
suppression; an escaping callback error leaves its suppression sticky.

IT state is not reset on successful stop. A terminal instruction can consume
only part of an existing IT sequence; follow-up calls and probe instructions
must observe the remainder. Errors and nested IT retain their incremental
native state. Preserve exact complete decoded observations and diagnostics,
including late operand-conversion failures.

## Explicit copy, capacity and borrowing boundaries

Build an empty BasicBlock and append cloned Instructions directly to its
`instructions_mut()` vector. Do not use BasicBlock::add, which rebases later
addresses from the prior labeled next address. Direct vector construction
preserves native BasicBlock(vector)'s supplied labels and avoids a second
temporary vector and standard allocation at final construction. Defined
scalar, operand, opcode-tail, flag and effect payloads remain exact.

Native Instruction copying omits Thumb initialization. Neither returned
copies nor transient reallocation copies have that flag queried by the
observer. Rust uses the already accepted ADR-029 safe clone(false) policy
for returned values; check it directly in Rust without claiming native
equivalence for the undefined field. There is no field mask or normalization
in the defined native output. The serializer records CPU Thumb separately.

There is no native count cap. Do not introduce a hard limit, timeout or
successful truncation. Propose `try_reserve(1)` on the result vector after
successful decode and before appending the clone, returning exactly
`Context::disassemble_until_control_flow(): Unable to reserve instruction capacity.`
on capacity failure. This is an explicit Rust allocation boundary, not
native allocator-message equivalence. Keep earlier decoder/Context effects.
Internal operand/String clone allocations retain their existing standard
allocation behavior; exact capacity and allocation counts are outside the
contract. Do not probe exhaustion or nonterminating callback-generated code.

Scoped callbacks may decode a separate local instruction/block. Mutating a
suspended internal result/current instruction, active CPU lifecycle/donor
replacement, arbitrary callback opcode/LEA/size edits, arbitrary graphs and
full destructor lifetimes remain separate. The mutable user filter overload
has no implementation approval under this plan.

## Measured native evidence and analyzer

The new observer checks 4,306 finite scenarios: 1,369 each for AArch64,
ARM32 and Thumb, plus 199 unconfigured cases. Every complete overload output
equals a separately written source-derived outer loop of native byte reads,
single-instruction decoding, copied append, cursor advancement and stop.
Ten additional repeats yield 43,060 exact native comparisons. One pass
retains 215,104 complete ordered rows and performs 436,777 explicit Python
source-derived assertions. Six equivalent JSON variants and 67 invalid
requests freeze 4,379 future bridge inputs.

Coverage spans seventeen program shapes, five cursor boundaries, thirteen
callback modes and three direct/scoped entry routes. Programs include
undefined starts/gaps, partial buffers, invalid first/later decode, return,
branch, call, control-flow-only returns, a terminal instruction before
defined invalid code, late operand conversion, IT and nested IT. Callback
modes cover observation, byte patching, early/later fetch errors, PC/mode
mutation/errors, nested count/stop decoding, memory clearing, temporary
descriptor edits and mid-fetch patches. The selected matrix is not fully
Cartesian. Two calls per scenario retain ordered state/memory, complete
block display/endpoints/instructions, callbacks, errors and follow-up probes.

Python independently checks guards, successful cursor/label separation,
wrapping, successful-result captured bytes, observed callback sequencing,
control-flow inclusion/stop, block shape/display/endpoints, sparse memory,
live PC/mode, suppression and retry persistence. Captured-buffer and
termination assertions apply to successful outer results. Callback-count
assertions are conditional on observed callbacks; the Python checker alone
would not reject an entirely missing callback stream. Full callback dispatch
completeness remains native composition/repetition evidence. Both native
compositions share the CPU decoder. Full
decoded fields, late failures and hidden IT probe outcomes remain native
regression data, not an independently implemented ARM decoder. No final row
is projected. Escaping display LF for JSON retains the original string value.
[Model review and limits](control-flow-disassembly-planning/MODEL-REVIEW.md).

`rust-anything analyze` selects `control_flow_disassembly.py` as start_here:
one package, one ready wave-0 PyO3 adapter, readiness 87 and priority 66.
There are no keep, blocked, external dependency, none-fit or unknown-fit
entries in this seam; that is not a whole-library readiness claim. Its
listed risks were inspected at adapter lines 28, 30, 32 and 33: exception
handling, strict key-set equality, fixed tuple lookup and exact integer
type/domain checks. These are not UTF-16 offsets or observable unordered
iteration. Preserve bool/float rejection, duplicate-key JSON behavior and
the exact invalid-request result in the later port.

Production needs std and current binding-free cores only. Existing Capstone
remains a partial fit (Rust 5.0.6 versus native 5.0.7); finite exact replay
does not imply arbitrary-byte decoder equivalence. Solver and LLVM are
unnecessary here; their later decisions remain open with ARM execution/IR
and the other previously deferred whole-library work.

## Implementation acceptance sequence

After approval, claim only this implementation unit and preserve the entry
dirty boundary. Bridge the dedicated adapter and record all frozen inputs
before production changes. Keep original observations, cases and generated
bindings unchanged. Introduce no tolerance, known difference or waiver.

Implement the documented owner/scoped API and meaningful binding-free tests:

- Architecture/undefined-start precedence, empty block display and exact
  endpoint errors; sparse gaps and partially undefined full fetches.
- Include and stop at branch, return and call, including control-flow-only
  flags and a defined invalid suffix; fetch all 16 terminal bytes without
  fetching a later instruction.
- Cursor versus zero-PC labels, decoded-size advance, Thumb two/four-byte
  widths, wrapping u64 and ARM32 high addresses; preserve supplied labels
  through block construction and return copied-false Thumb.
- Direct/scoped memory/register entry, captured descriptor address, callback
  patches/clears, live PC/mode changes, nested separate decodes, early/later
  failures, sticky suppression and retry using actual CPU state.
- Pending IT after a successful control-flow stop, nested IT and late decode
  errors, with follow-up probes that distinguish hidden state.

Run build, exact diff for every recorded/frozen case, bridge-inclusive
benchmark, four shadow modes and gate. Report any slowdown plainly; fixture
setup/JSON/observations/bridge timing does not establish direct API or whole
application speed. This planning checkpoint has no new Rust gate or speed
claim.

Run relevant retained Context/CPU/Instruction/BasicBlock diffs and required
workspace fmt, locked offline all-target check, warnings-denied Clippy,
tests and debug/release builds. Verify existing source/dependency pins and
historical boundaries without resealing earlier verifiers. Update glossary,
map and handoff, then stop at this unit. Source activation is not proposed.

## Preservation and reproduction

The 7,037-file entry dirty boundary is preserved through 7,034 unchanged
in-place files and three exact tracking-document before-images. Earlier
uncommitted Rust/Cargo/evidence remains intact. A fresh retained map-pin
check uses ADR-105 mirrors: 55 adapters, 101,500 cases, no upstream change.
Earlier Rust diffs/gates/tests/benchmarks remain historical ADR-105 evidence.
Production/Cargo bytes are unchanged, so this checkpoint does not repeat
those checks or claim a new implementation result.

```powershell
$stopDecodePythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
& "$stopDecodePythonRoot/python.exe" rust/control-flow-disassembly-planning/build.py
& "$stopDecodePythonRoot/python.exe" rust/control-flow-disassembly-planning/verify.py
```

Use isolated Python 3.14.6. Verification phases are native, map and report;
compilation and DLL-loaded runs must remain separate processes. The audited
rust-anything executable and pinned native dependencies are fingerprinted.
Frozen evidence rejects changed bytes; observer/tool rebuilds need separately
audited artifacts. Keep original C++, earlier verifiers and receipts intact.

Load rust-anything next and await approval of this one concrete unit and
its explicit safe copy/capacity boundaries before implementation.
