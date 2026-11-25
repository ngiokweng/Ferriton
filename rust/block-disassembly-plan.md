# Context in-place BasicBlock disassembly plan

ADR-104 is native planning only (2026-11-25), claim
`codex-block-disassembly-plan-2026-11-25` (planning complete). The user
requested continuation after completed ADR-103. This concrete implementation
unit requires approval before bridge generation, rust-anything recording or
production edits. Whole-library ARM32/AArch64 migration remains incomplete.

[Primary-source contracts](research/block-disassembly-contracts.md) |
[Native results](block-disassembly-planning/native-results.json) |
[Validation](block-disassembly-planning/validation.json) |
[Frozen inputs](block-disassembly-planning/inputs.jsonl) |
[Retained map](block-disassembly-planning/PORT_MAP.md).

## Proposed order and first unit

| Wave | Unit | Dependency and state |
| --- | --- | --- |
| 0 | Context in-place BasicBlock disassembly | Proposed first implementation; verified BasicBlock and single-instruction Context decoding already exist |
| 1 | Memory disassembly stopping after control flow | Later separate plan; depends on existing count-bounded memory decoding and BasicBlock |
| 2 | Memory disassembly with a mutable filter | Later separate plan; callback/vector/reentry contract still needs characterization |

Wave 0 implements only `Context::disassembly(BasicBlock&, uint64 addr=0)`.
It does not construct a block from memory or run instructions. Add these
documented owning and scoped methods in `rust/arm-context-core/src/lib.rs`:

```rust
pub fn disassemble_block(
    &mut self,
    block: &mut BasicBlock,
    address: u64,
) -> Result<(), String>
```

Explicit Rust `address = 0` represents the native default. Reuse the actual
stored Instructions through `BasicBlock::instructions_mut`, the existing
single-instruction method and the Context's current CPU. The scoped
`CallbackContext` method delegates to its owner. No block/Context cloning,
buffer concatenation or decoder reconstruction is needed.

Propose a verification crate at `rust/block-disassembly-unit`, a dedicated
adapter at `rust/reference/block_disassembly.py`, evidence under
`rust/block-disassembly-integration` and binding-free tests at
`rust/arm-context-core/tests/block_disassembly.rs`. The verification package
is the only proposed Cargo addition. Existing core dependencies suffice;
no new external production dependency or unsafe code is proposed. Generated
bindings remain tool-owned; the bridge port belongs in its `src/port.rs`.

## Defined behavior to preserve

The owning architecture guard runs first, even for an empty block. An
unconfigured Context returns exactly
`Context::checkArchitecture(): You must define an architecture.` without
changing block values. A configured empty block succeeds without decoding
or reading PC.

For each live element, assign the local caller cursor, decode that element
in place, then advance the local cursor by its resulting decoded size with
wrapping u64 arithmetic. Discontiguous supplied addresses are overwritten.
An input buffer holding several instructions still contributes only the
first decoded instruction's size. Branch/return/control-flow metadata does
not stop this overload. It performs no opcode fetch from concrete memory.

The local cursor and decoded instruction address must stay distinct.
At cursor zero, the CPU's existing PC fallback changes the current
instruction label. It does not change the block cursor. For example,
PC `0x4000`, cursor zero and a four-byte decode produce first label
`0x4000` and second cursor `4`. Do not advance using `next_address()`.
The same fallback can recur after unsigned wrap to zero. ARM32 does not
truncate the block cursor to 32 bits.

A failure stops immediately without rollback: retain earlier successful
element mutations, the current element's assigned cursor and partial decoder
writes, CPU IT state, physical PC/mode and callback effects/suppression.
Subsequent elements remain untouched. Size-zero failure occurs after the
outer address assignment but before operand clearing or PC fallback. Retry
starts from the new caller cursor with existing instruction and CPU state.
Keep exact diagnostics, including the native `definied` spelling.

Preserve complete physical opcode tails, thread/scalar values that decoding
does not overwrite, effects and anchored AST/expression identities. Use live
values rather than cloning successful results into the block. Native ARM32
selects its decoder handle before a PC callback but publishes the live Thumb
flag; later elements observe remaining live mode. AArch64 retains an
initialized slot's Thumb. IT conditions carry between elements, calls,
separate nested decodes and failures. Reuse the incremental decoder updates
and sticky callback suppression already implemented under ADR-099.

## Explicit safe boundaries

The existing safe Rust opcode-size rule applies only when an element is
visited. Assign its cursor first; then its single-instruction method may
return `Instruction::disassemble(): Opcode size exceeds the 16-byte buffer.`
Do not prevalidate the entire block, since that would suppress earlier
defined mutations. The native observer never probes sizes above physical
storage. The Rust guard is an accepted safety boundary to verify directly,
not native undefined behavior to record or normalize.

Native copied Instruction Thumb is uninitialized. The observer finishes all
vector growth, assigns fixture values, explicitly initializes each live
slot's Thumb, and performs no later block copy or reallocation. Only these
defined flags are read. A nested local block also uses default-constructed
slots. The existing ADR-029/ADR-103 Rust copied-false policy remains, but
in-place decoding must not reset an already initialized slot to false.

Scoped callbacks may decode a separate local block or instruction. Mutation
or resizing of the same suspended block, overlapping mutation of the
currently borrowed instruction, active CPU lifecycle/donor replacement and
custom callback opcode/LEA/size edits remain outside this bounded unit.
Existing raw mutable Vec move/allocation and graph/borrow boundaries remain.
No allocator exhaustion, invalid-enum, native overread, arbitrary opcode or
arbitrary graph-lifetime parity is inferred.

## Measured native evidence and analyzer

The pinned observer checks 1,383 scenarios: 406 each for AArch64, ARM32 and
Thumb, plus 165 unconfigured cases. Every complete native output equals a
separate source-derived outer loop composed from native single-instruction
decoding. Ten additional native repeats per scenario produce 13,830 exact
comparisons. One pass retains 36,213 complete ordered rows and performs
101,766 explicit Python source-derived checks. Six equivalent JSON variants
and 88 invalid requests freeze 1,477 future bridge inputs.

The coverage-selected matrix spans eleven program shapes (including an
empty block, branch, return, multi-instruction buffer, first/later zero-size,
invalid decode, late operand conversion and IT/nested IT), six cursor starts,
five callback actions, three entry routes, seeded/bare payloads and
explicit/default native arguments. Addresses include zero, ordinary,
u32-boundary and u64-wrap values. Callback actions cover observation,
PC/Thumb mutation, throwing PC reads and nested separate-block decode.
Entry routes are direct, memory callback and register callback. Both calls
in each scenario retain complete before/after observations and statuses.
This is not the full Cartesian product.

The Python model checks successful cursor/PC separation, wrapping, stable
vector shape, configured empty/unconfigured/first-size guards, initialized
slot observations, unchanged effects/identities and retry persistence.
The native composition independently checks outer orchestration while
sharing the same native CPU decoder. Full IDs/text/operands, late failures
and hidden IT progression are retained native regression evidence, not an
independent decoder implementation. No final row is projected or masked.
Escaping LF for JSON preserves the original block display value.

`rust-anything analyze` selects `block_disassembly.py` as `start_here`:
one package, one ready wave-0 adapter, PyO3, readiness 87 and priority 66.
There are no `keep`, `blocked`, external dependency or unknown-fit entries
in this verification seam. This does not describe whole-library readiness.
The listed risk sites were read: `adapter/block_disassembly.py:32` indexes
a fixed tuple, `:30` checks a JSON key set, and `:33` checks strict integer
types/domain limits. These are not native UTF-16 indexing or observable
unordered iteration. Preserve adapter bool/float rejection, duplicate-key
JSON behavior and exact invalid-request text in the later bridge.

Production uses std and existing BasicBlock/Instruction/Context/CPU cores.
Existing Capstone remains a partial dependency fit (Rust 5.0.6 versus pinned
native 5.0.7); exact replay covers this bounded matrix rather than arbitrary
instruction bytes. Solver and LLVM are unnecessary for this unit.

## Implementation acceptance sequence

After approval, claim this single implementation unit and preserve the
entry dirty boundary. Bridge the dedicated adapter and record every frozen
input before production changes. Preserve all recorded cases and generated
bindings unchanged; do not edit observations or introduce waivers/tolerance.

Implement owning/scoped methods and meaningful binding-free tests for:

- Architecture-before-empty checks; explicit zero versus original addresses;
  PC fallback versus local cursor, decoded-size advancement and u64 wrap.
- Branch/return continuation, existing live values, complete partial failure
  order, untouched suffixes and retry using the actual CPU.
- Direct and scoped memory/register entry, throwing PC callbacks and sticky
  suppression, nested separate blocks and persistent Thumb/IT state.
- Initialized AArch64 Thumb retention, ARM32 live Thumb writes, retained
  graph identities/effects and per-visited oversized-size rejection after
  earlier successful elements, without native undefined probes.

Run build, exact diff for all new cases, bridge-inclusive benchmark, four
shadow modes and gate. Completion requires gate passing and every frozen
input matching. Report a slower scenario benchmark plainly; do not infer
direct API or application speed from transport/fixture timing.

Run relevant retained Context/CPU/Instruction/BasicBlock diffs and required
workspace fmt, locked offline all-target checks, warnings-denied Clippy,
tests and debug/release builds. Check original source/dependency pins and
historical boundaries without resealing old verifiers. Update glossary,
map and handoff, then stop at this unit. Source activation is not proposed.

## Preservation and reproduction

The 6,897-file entry boundary is preserved through 6,894 identical in-place
files and three exact document before-images. Previous uncommitted
ADR-101/ADR-103 Rust, Cargo, recordings and evidence remain intact. A fresh
recording-pin map check retains 54 adapters/99,812 cases using ADR-103's
existing mirrors. Previous Rust diff/gate/test/benchmark results remain
historical; no new Rust implementation validation is claimed here.

Only the new observer, native composition/repeats, Python checks, analyzer,
retained map-pin check and preservation audit ran. Production/Cargo bytes
are unchanged, so repeating workspace tests or Rust benchmarks is unnecessary.

```powershell
$blockDecodePython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
& $blockDecodePython rust/block-disassembly-planning/build.py
& $blockDecodePython rust/block-disassembly-planning/verify.py
```

Use isolated Python 3.14.6. Keep compilation and DLL-loaded verification in
separate processes. Verifier phases are `native`, `map` and `report`; frozen
evidence rejects byte changes. Native toolchain or observer rebuilds producing
a different DLL require separately audited evidence. Await approval of this
concrete first unit and its explicit boundaries before implementing it.
