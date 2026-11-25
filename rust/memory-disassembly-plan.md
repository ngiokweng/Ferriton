# Count-bounded Context memory disassembly: proposed Rust unit

ADR-100, claim `codex-memory-disassembly-plan-2026-11-24`, prepares one
implementation unit after completed ADR-099. The user's continuation starts
this planning checkpoint. The concrete implementation and its explicitly
documented safe boundaries below await approval before bridge generation,
rust-anything recording or production changes.

[Primary-source contracts](research/memory-disassembly-contracts.md) |
[Native observations](memory-disassembly-planning/observations.jsonl) |
[Validation](memory-disassembly-planning/validation.json) |
[Measured retained map](memory-disassembly-planning/PORT_MAP.md).

## Proposed API and integration

Add documented owner and scoped methods:

```rust
pub fn disassemble_memory(
    &mut self,
    address: u64,
    count: usize,
) -> Result<Vec<Instruction>, String>
```

Implement them on `ArmContext` and `CallbackContext`. They decode at most
`count` consecutive instructions from concrete memory, including instructions
after branches/returns. An undefined next start returns the completed prefix.
A fetch/callback/decode error returns an error without a partial vector,
retaining committed memory/PC/Thumb, callback suppression and decoder IT state.
This count overload does not require BasicBlock or instruction execution.

Reuse the actual owning CPU and ADR-099's in-place `disassemble`. Add the loop
to `arm-context-core/src/lib.rs` and focused binding-free tests. The scoped
method delegates to its owner. Preserve existing API signatures, dependency
entries, CPU converters and callback-free registry methods. No new external
production crate, unsafe code, source activation, second CPU or JSON-based
production algorithm is proposed. A new PyO3/native fixture is verification
transport only and remains outside the production dependency closure.

## Exact defined behavior

1. Check Context architecture before any count/capacity/memory work, including
   count zero. Configured zero count returns an empty vector without callbacks.
2. Reserve result capacity before the first defined-byte check, subject to the
   documented safe allocation boundary below. Do not silently cap count.
3. Check only whether the current start byte is defined, without callbacks.
   Undefined starts stop immediately; callbacks cannot populate them on demand.
4. Fetch exactly 16 bytes in ascending wrapping-u64 address order. Each byte
   dispatches the native address-overload callback before physical lookup;
   missing bytes return zero without becoming defined. Fetches occur even for
   two-byte Thumb instructions. Earlier captured bytes survive later writes.
5. Use the existing private `read_concretization_byte` or factor its exact
   captured-address semantics into a shared private helper. It refreshes the
   temporary MemoryAccess through the existing callback machinery but reads
   the original captured address despite descriptor edits. Existing generic
   `read_memory_area` takes a different path and must not be adopted blindly
   or changed globally in this unit.
6. Construct a fresh Instruction from all 16 fetched bytes at the current
   cursor. Decode through the already verified in-place API. Fetch callbacks
   precede ARM32 decoder selection; zero-PC callbacks follow that selection.
   Keep selected versus live Thumb, IT progression, error ordering and sticky
   per-kind callback suppression on the current CPU/Context.
7. Copy the successful instruction into the result using `Instruction::clone`
   under ADR-029's safe copy policy. Advance the loop cursor with
   `cursor.wrapping_add(decoded_size)`, independently of an instruction address
   replaced by zero-PC fallback. Physical PC is not advanced by this loop.

ARM32 explicit memory addresses remain u64, including values above 2^32.
The complete physical opcode tail is retained after the decoder refines size.
Fresh result instructions have empty effects/expressions and native scalar
defaults. A later error discards the vector while preserving prior Context
mutations and decoder state, including a successful IT before a later fetch
failure. Retrying is a new call against that retained state.

## Explicit safe boundaries for approval

Native `ret.push_back(inst)` invokes an Instruction copy constructor whose
`copy` function omits Thumb initialization. The observer never queries that
undefined field on native vector copies. It does query CPU Thumb, every other
defined instruction scalar, the complete opcode buffer, text/printing and
active/inactive operand payloads. There is no normalization of a queried
Thumb value and no native returned-Thumb equivalence claim.

The Rust proposal follows existing ADR-029: `result.push(instruction.clone())`
sets copied Thumb to **false**, even for a decoded Thumb instruction. Moving
the instruction would retain decoded Thumb and would change that policy.
Require a direct Rust test of copied false separately from native replay.
Approval of this plan includes this explicit undefined-native-field boundary.

Use `Vec::try_reserve_exact(count)` after the architecture guard. Map capacity
overflow or allocation failure to the documented Rust error
`Context::disassemble_memory(): Unable to reserve instruction capacity.`
Do not panic, cap count, or return an empty result before attempting reserve.
This diagnostic is a safe Rust boundary, with no exact native allocator/error
message claim. Add an impossible-capacity (`usize::MAX`) Rust-only test that
fails before callbacks or memory access; do not run memory-exhaustion probes.
Native recorded counts are 0, 1, 2 and 5. Ordinary finite requests still use
the exact loop above, without a hard count restriction.

## Native evidence and analysis

The unchanged pinned build observes 3,468 scenarios: 1,076 each for ARM,
Thumb and AArch64, plus 240 unconfigured. Ten additional repeats give
34,680 exact deterministic comparisons. Each pass retains 84,841 ordered
observation rows and checks 684,115 explicit source-derived invariants.
Every scenario makes two calls to observe retry and retained state.

The corpus crosses 12 sparse programs, counts 0/1/2/5 and start addresses
0x1000, zero, u64::MAX-1, 0xffffffff and 0x100000000. Programs include
NOPs, branch/return continuation, partial/undefined tails, a first-byte-only
buffer, gaps, invalid instructions and Thumb IT/nested-IT streams.
Twelve callback choices cover disabled/logging, first/middle fetch mutation,
clear after precheck, mode mutation from memory/PC callbacks, early and later
fetch failure, PC failure, descriptor-address mutation and nested decoding.
Owner calls and native memory/register callback entries exercise independent
per-kind suppression. Complete failures and subsequent native results are
retained without projection or tolerance.

The independent checks cover guards, sparse defined/value state, callback
order, captured bytes/addresses, cursor-versus-PC labeling, fresh effects and
CPU state. Successful decoded sizes are regression inputs to some cursor
checks; a failed Thumb call exposes no vector, so its fetch groups check only
the permitted two/four-byte increment. Full decoded IDs/text/operands, late
decoder errors and hidden IT progression remain unprojected native regression
evidence. The model does not independently implement Capstone. The returned
native Thumb field is excluded for the source-derived reason above.

Six valid transport variants and 88 malformed requests freeze 3,562 future
bridge inputs. They cover exact integers, bool/float rejection, Unicode and
escaped/duplicate keys, plus overwritten NaN/Infinity values under Python
JSON parsing. These are native planning observations, not a new Rust diff.

`rust-anything analyze` selects `memory_disassembly.py` as the sole
`start_here` unit: adapter package, wave 0, ready/readiness 87, PyO3. There
are no keep/blocked units or external dependency entries in this seam. This
does not measure the remaining C++ library's migration coverage. Analyzer
risks at lines 30, 33, 35 and 36 were inspected: exception handling, unordered
schema membership, fixed tuple lookup and exact-type checks. There is no
source-language string offset or regex algorithm to port. No tests exist in
the seam; the frozen native corpus is its characterization suite.

Dependency fits: std and existing verified types suffice. Existing Capstone
remains a **partial** fit (Rust 5.0.6 versus oracle 5.0.7), so finite successful
replays cannot establish arbitrary opcode equality. Existing verification
Python/PyO3/JSON remain outside production. No missing dependency is replaced
silently with handwritten infrastructure.

## Implementation order after approval

1. Create the reference from the frozen adapter with only its DLL location
   adjusted. Bridge one unit and record every frozen input plus generated
   cases before editing production. Preserve all defined native fields.
2. Add the owner loop, checked capacity, captured-address byte fetch and
   scoped delegate. Reuse existing Instruction construction/clone and actual
   CPU in-place decoding; preserve the old APIs and their recordings.
3. Implement only the new generated unit's `src/port.rs` verification adapter.
   Refresh tool-owned bindings after any signature change. Query actual Rust
   state and defined instruction fields; test deterministic copied Thumb
   directly without pretending native initializes its returned flag.
4. Add binding-free owner/scoped tests for count-zero/unconfigured ordering,
   undefined starts, zero-filled tails, branch continuation, cursor versus PC,
   u64 wrap/high ARM32 addresses, 16 byte callbacks, captured/mid-fetch bytes,
   descriptor-address edits, nested entry, sticky failures and IT retry.
   Preserve the existing helper's LEA refresh behavior; custom callback LEA
   AST/size mutations are outside this finite native fixture and must not be
   presented as newly characterized by it. Include the Rust-only capacity and
   clone-policy tests.
5. Build, diff every case, benchmark with scenario/bridge costs disclosed,
   run all four shadow modes and pass the source-aware gate. Rebuild/replay
   all 52 retained adapters; run locked offline workspace checks, save a new
   measured map/preservation receipt and stop after this one approved unit.

BasicBlock/filter/stop-at-control-flow overloads, arbitrary instruction
families and callback metadata/LEA mutations, same-instruction alias edits,
active lifecycle/donor replacement, full graph/destructor lifetimes, ARM
execution/IR, solver and LLVM remain separate. Whole-library migration is
incomplete. No original-source activation is proposed.

## Preservation and reproduction

The initially clean repository has 6,563 tracked files. Preserve 6,560 in
place and three exact tracking-document before-images under this checkpoint.
Production Rust, Cargo manifests/lock, prior recordings/generated bindings,
native source pins and historical evidence retain their bytes. Historical
verifiers retain their original boundaries and are not resealed.

The current checkpoint verifies all 52 retained adapters against 94,608
native/Rust cases, with unchanged recording source pins. Workspace fmt,
locked offline all-target check, warnings-denied Clippy, 843 tests and
debug/release builds pass, as sealed in validation.json. The measured
map reflects retained adapters only. There is no new Rust bridge, diff,
gate, benchmark, shadow or source activation at this planning checkpoint.

```powershell
$memoryPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$memoryPythonRoot;$env:PATH"
python rust/memory-disassembly-planning/build.py
python rust/memory-disassembly-planning/verify.py
```

Phases: native, workspace, retained, map, report. Keep compilation and
DLL-loaded phases in separate processes. Build diagnostics stay under
native-build/logs; complete command logs stay under logs. Approval is the
next step because rust-anything's plan stage requires approval of the
concrete plan and first unit, including the safe boundaries stated here.
