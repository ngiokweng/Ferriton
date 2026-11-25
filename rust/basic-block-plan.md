# Native BasicBlock value-container plan

ADR-102 is native planning only (2026-11-24), claim
`codex-basic-block-plan-2026-11-24` (planning complete). The user requested
continuation after completed ADR-101. This concrete unit and the safe
boundaries below require approval before production implementation or bridge
generation. The whole ARM32/AArch64 library remains incomplete.

[Primary-source contracts](research/basic-block-contracts.md) |
[Native results](basic-block-planning/native-results.json) |
[Validation](basic-block-planning/validation.json) |
[Frozen inputs](basic-block-planning/inputs.jsonl) |
[Retained adapter map](basic-block-planning/PORT_MAP.md).

## Proposed order and first unit

| Wave | Unit | State / dependency |
| --- | --- | --- |
| 0 | Standalone BasicBlock value container | Proposed first implementation; verified Instruction already exists |
| 1 | Context in-place BasicBlock disassembly | Separate later plan; depends on BasicBlock and ADR-099 |
| 2 | Memory decoding with control-flow stop or mutable filter | Separate later plan; depends on BasicBlock and ADR-101, with filter/reentry design still open |

Wave 0 ports the native class rather than treating a Python list as its API.
Native Python `getInstructions` copies its vector, whereas C++ returns its
live vector reference. The C++ observer is therefore the behavior oracle.
Context decoding, callback dispatch and instruction execution are not needed
to implement this container.

Propose a documented public `BasicBlock` next to `Instruction` in
`rust/ast-foundation-unit/src/port.rs`, re-exported through the existing
binding-free `ferriton-ast-foundation-core`. Its only data is
`Vec<Instruction>`; it uses standard-library operations and the verified
Instruction copy/assignment rules. Add a dedicated verification crate at
`rust/basic-block-unit`, adapter at `rust/reference/basic_block.py`, evidence
under `rust/basic-block-integration` and direct binding-free tests at
`rust/ast-foundation-core/tests/basic_block.rs`. The new verification package
is the only proposed Cargo addition; no external production dependency or
unsafe code is needed. Generated bindings remain tool-owned.

Proposed methods:

| Rust API | Contract |
| --- | --- |
| `new() -> Self`, `Default` | Empty block |
| `from_instructions(&[Instruction]) -> Self` | Copy supplied values without rebasing addresses |
| `Clone`, `clone_from`, `assign_from(&Self)` | Independent instruction values, shared AST/expression handles; destination-slot Thumb rules below |
| `add(&Instruction)` | Copy before append; only a newly appended non-first instruction gets the preceding instruction's next address |
| `remove(u32) -> bool` | Invalid position returns false; valid erase preserves remaining addresses and assignment semantics |
| `instructions() -> &[Instruction]` | Borrow stored instructions |
| `instructions_mut() -> &mut Vec<Instruction>` | Expose live storage, with the explicit Rust Vec boundary below |
| `size() -> usize` | Instruction count, including zero-sized instruction metadata |
| `first_address()`, `last_address() -> Result<u64, String>` | First/last instruction start; exact native empty-block errors |
| `Display` | Instruction display joined by one LF, without trailing LF; empty string for empty block |

## Defined behavior to preserve

Vector construction, copy and assignment preserve arbitrary supplied
instruction addresses. Sequential `add` instead rebases only the new copy
when the block is nonempty. Compute next addresses with wrapping u64
addition, including ARM32 values above 2^32. Size is instruction count;
last address is the last start, not its next address. Metadata sizes 0,
1, 2, 4, 16, 17 and u32::MAX are defined here: no opcode slicing or decoding
occurs, so size above 16 must not acquire a decoder guard.

Removal never rebases following instructions. Live instruction/vector edits
immediately affect endpoints, display and later additions. Copying preserves
the full physical 16-byte opcode tail, all defined scalars, active/inactive
operand payloads, effects and anchored expression identities. Independent
address/text/immediate edits do not change another block's copied values;
mutations to a shared expression remain visible to every retained handle.

Return these exact endpoint errors without panic:

- `BasicBlock::getFirstAddress(): No instruction in the block.`
- `BasicBlock::getLastAddress(): No instruction in the block.`

Native `add` accepts a source inside its own block because it copies before
any vector reallocation. Rust callers must first copy that member to a local
value to satisfy borrowing rules; the verification facade will do that.

## Explicit safe boundaries for approval

Native Instruction copy construction omits initialization of Thumb. The
observer never reads copied native Thumb, including through printing or its
defined-field serializer. It does not read then normalize an undefined
value. Proposed Rust construction/clone/add uses the existing ADR-029
Instruction clone policy: newly copied values safely have Thumb false.
Previously stored Rust values keep their initialized state when Vec grows;
the corresponding native reallocated copies have no defined Thumb parity.
Direct Rust tests must establish these safe rules separately from native
recording replay.

Native Instruction assignment preserves an initialized destination Thumb.
This is observable during native vector assignment within reserved capacity
and during erase. Implement `BasicBlock::assign_from` with explicit
`Instruction::assign_from` on overlapping slots, cloning any appended
suffix and truncating excess slots; `clone_from` uses that same operation.
Implement `remove` by assigning each successor into its preceding slot,
then popping the final element. Plain `Vec::remove` would move source Thumb
and fail this defined native behavior. Self-assignment is a no-op natively;
ordinary safe Rust cannot form the corresponding simultaneous aliases.

The raw `instructions_mut` Vec accessor permits structural edits, but its
external operations follow Rust move semantics. It does not promise C++
vector capacity, reallocation, assignment or initialized-Thumb behavior for
arbitrary externally applied Vec operations. BasicBlock's own methods do
preserve the defined slot rules above. Characterized raw erase/insert edits
compare every defined snapshot field except copied Thumb; the dedicated
initialized-Thumb rows exercise explicit block assignment and remove.
Approval includes this public accessor boundary; it is not silently treated
as complete C++ vector equivalence.

No allocator-exhaustion probe, native allocation-error text, null pointer
stream dereference, stream formatting-state/flush parity or full graph
destructor lifetime is claimed. Standard Vec allocation follows existing
library policy; no hard size cap is proposed. Finite value fixtures do not
prove arbitrary graph payloads. Existing Capstone remains a partial fit
(Rust 5.0.6 versus native 5.0.7), but this unit does not call either decoder.

## Native evidence and analyzer result

The pinned native observer exercises 1,146 scenarios: 382 each for ARM32,
Thumb and AArch64 fixture contexts. These contexts supply verified seeded
Instruction payloads; the container itself is architecture independent.
Each scenario repeats ten additional times, yielding 11,460 exact repeat
comparisons. One pass retains 17,766 complete defined rows and performs
59,022 explicit source-derived checks. Six equivalent JSON variants and
68 invalid requests freeze 1,220 future bridge inputs.

The fixture matrix covers every one of thirteen operation families against
all six addresses and all seven size patterns, through both vector and
sequential-add construction. It is a coverage-selected matrix, not the full
Cartesian product. Families include both endpoint errors, wrapped/duplicate
addresses, zero and large size metadata, invalid removal, independent
copy/immediate edits, self-alias add, self-assignment, direct vector edits,
shared expression comments, default instructions, assignment with equal/
shrinking/growing lengths, forced capacity growth and initialized Thumb
retention during first/middle/last removal. Native Thumb is queried only
after explicit initialization with no subsequent copy construction of the
queried slots. New suffixes and reallocated copies are never queried.

The independent model derives container transitions, endpoint diagnostics,
address arithmetic, printing and known Thumb rules from source. Complete
native seed operand/effect payloads are regression inputs to that model;
their implementations are not independently reimplemented. Every final
defined row remains in the exact comparison without field projection.

`rust-anything analyze` selects `basic_block.py` as `start_here`, one
verification adapter package in wave 0, using PyO3. There are no `keep` or
`blocked` units and no external dependency entries in this seam. Its listed
adapter risks were read in place. This is seam analysis and does not
describe whole-library completeness. Research identifies no missing Rust
crate for the value container; std and existing Instruction suffice.

Readiness is 87, priority 65. The reported string-offset and unordered-
iteration sites are fixture-domain tuple selection and JSON key-set
validation, not native UTF-16 indexing or output order. Preserve exact
integer typing (reject booleans/floats), domain limits, JSON parsing behavior
and invalid-request results in the later verification port. The native
container's higher-risk copy/Thumb and graph-identity contracts were
researched separately against pinned C++ and the installed STL sources.

## Implementation acceptance sequence

After approval, claim one implementation unit and preserve the initial dirty
boundary. Bridge the dedicated adapter, record every frozen input before
production edits and retain all cases unchanged. Port only the new bridge's
`src/port.rs`; production behavior lives in the shared binding-free type.

Add meaningful direct Rust tests for native-defined remove/assignment Thumb,
copied-false policy, full-u32 metadata sizes, wrapping arithmetic, empty
errors, value isolation, shared anchored expressions and the mutable Vec
boundary. Run build, full exact diff, benchmark including bridge overhead,
four shadow modes and gate. A unit is complete only with gate passing and
every frozen input matching. Report a slower benchmark honestly; do not
infer direct API speed from the scenario transport timing.

Run relevant retained Instruction/AST/Context/CPU diffs, unchanged native
planning replay and required workspace checks after shared production edits.
Preserve all old recordings, generated bindings, source/dependency pins and
historical verifier boundaries. No original-source activation is proposed.
Update map/handoff with measured evidence and stop after BasicBlock, before
starting a Context overload.

## Preservation and reproduction

All 6,758 initial files retain their boundary: 6,755 remain byte-identical
in place and the three tracking documents retain exact before-images.
Prior dirty production/Cargo changes from ADR-101 are preserved rather than
reset. Historical verifiers and evidence are not resealed. The fresh
retained-map check uses ADR-101's existing recording-normalized mirrors:
53 adapters and 98,381 cases retain their original recording pins. Its last
diff numbers remain historical; no retained replay or new Rust gate is
claimed by this planning checkpoint.

Only the new native observer/model, analyzer, recording-pin map check and
preservation audit were run. Existing Rust/Cargo files are byte-identical
to entry, so prior workspace tests and Rust benchmarks were not rerun.

```powershell
& "rust/context-lea-planning/native-build/venv/Scripts/python.exe" rust/basic-block-planning/build.py
& "rust/context-lea-planning/native-build/venv/Scripts/python.exe" rust/basic-block-planning/verify.py
```

Use isolated Python 3.14.6. Keep native compilation separate from DLL-loaded
verification. Phases are `native`, `map` and `report`; frozen artifacts reject
byte changes. Build uses the existing pinned Triton/Capstone DLLs. Changed
source, toolchain or observer fingerprints require a separately audited
artifact, not overwriting this evidence. No Rust bridge, diff, gate,
benchmark, shadow or activation exists for this new unit yet.
