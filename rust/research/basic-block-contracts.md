# Native BasicBlock contracts

Planning research only. Pinned Triton commit:
`0ff0315021c416995e169334b25eb84f818caaeb`.
Native paths below are relative to `rust/oracle-native/triton-pinned/`.
No production dependency, Rust implementation or activation is proposed by
this evidence alone.

## Independent next unit

`src/libtriton/includes/triton/basicBlock.hpp:38-74` declares a value container
whose only data member is `std::vector<Instruction>`. Its implementation in
`src/libtriton/arch/basicBlock.cpp:16-97` requires no Context, CPU, Capstone,
solver, symbolic engine or callback dispatch. It can be characterized and
ported separately before Context block decoding and filter-driven memory
decoding. Instruction already exists in the binding-free
`ferriton-ast-foundation-core`; its manifest points at the existing verified
`rust/ast-foundation-unit/src/port.rs` implementation. No additional external
crate is necessary for the container.

## Public native behavior

| Operation | Exact defined behavior and primary source |
| --- | --- |
| Default constructor | Empty vector; `basicBlock.cpp:16-17`. |
| Vector constructor | Copy supplied vector as-is; it does not rebuild addresses through `add`; `basicBlock.cpp:20-22`. |
| Copy constructor / assignment | Copy vector; `basicBlock.cpp:25-32`. Element assignment differs from construction for Thumb; see below. |
| `add` | Copy input locally; if nonempty, overwrite only that copy's address with current last instruction's next address; append a copy; `basicBlock.cpp:41-46`. First addition keeps its supplied address. |
| `remove(uint32)` | Return false for out-of-range index without mutation; otherwise erase one element and return true; never rebase any address; `basicBlock.cpp:50-54`. |
| `getInstructions` | Return the actual mutable vector reference; `basicBlock.cpp:58-60`. Vector edits and instruction edits immediately affect endpoints, printing and subsequent additions. |
| `getSize` | Number of instructions, not total bytes; `basicBlock.cpp:63-65`. |
| First address | First element address; empty throws `BasicBlock::getFirstAddress(): No instruction in the block.`; `basicBlock.cpp:68-71`. |
| Last address | Last element start address, not end-exclusive address; empty throws `BasicBlock::getLastAddress(): No instruction in the block.`; `basicBlock.cpp:75-78`. |
| Stream output | Existing Instruction display joined by one newline, without trailing newline; empty emits no bytes; pointer overload delegates to object; `basicBlock.cpp:82-96`. Null pointer dereference is not a defined input. |

The native Python API must not be confused with the C++ API: Python
`getInstructions` first copies the vector and then wraps each Instruction
(`src/libtriton/bindings/python/objects/pyBasicBlock.cpp:166-175`). A Python-list
mutation therefore does not characterize the live C++ vector reference.
The Rust target is the native C++ contract; use a native observer for this
unit. Python endpoint exceptions are converted to TypeError by the binding
(`pyBasicBlock.cpp:156-161`); a native facade can record exception messages
without making that wrapper type a production Rust dependency.

`Instruction::getNextAddress` returns unsigned address plus u32 size
(`src/libtriton/arch/instruction.cpp:119-120`), so additions wrap modulo 2^64.
`Instruction::setSize` accepts the full u32 metadata range
(`instruction.cpp:302-304`); BasicBlock does not slice opcode storage or
decode, so size metadata above 16 remains a defined container input.
Printing delegates to `Instruction` formatting, including lowercase hexadecimal
address and `<not disassembled>` fallback (`instruction.cpp:548-551`).
Native stream flush/manipulator effects are not Rust string behavior; compare
the resulting text, with stream state tested separately only if required.

## Copy, alias and initialized Thumb rules

Native Instruction construction initializes Thumb false
(`instruction.cpp:20-36`). Its copy constructor calls `copy` without invoking
that default constructor (`instruction.cpp:52-54`), and `copy` omits Thumb
(`instruction.cpp:74-100`). Reading a newly copied native Thumb is therefore
outside defined behavior. Assignment also calls `copy`, retaining the
destination object's initialized Thumb (`instruction.cpp:68-70`). ADR-029
already accepts this boundary: Rust copied instructions safely use false;
Rust assignment preserves destination Thumb.

The existing Rust implementation implements these operations explicitly:

- `Instruction::clone` sets false while cloning all defined fields,
  `rust/ast-foundation-unit/src/port.rs:3597-3626`.
- `Clone::clone_from` delegates to `assign_from`,
  `port.rs:3629-3630`.
- `assign_from` saves destination Thumb, replaces the value with a source
  clone, and restores that Thumb, `port.rs:3861-3865`.
- `next_address` already uses wrapping addition, `port.rs:3652-3653`.

The local observer compiler uses MSVC 14.51.36231. Its installed primary STL
source is
`C:/Program Files (x86)/Microsoft Visual Studio/18/BuildTools/VC/Tools/MSVC/14.51.36231/include/vector`:

- Vector assignment returns immediately for self-assignment and otherwise
  delegates to `_Assign_counted_range`, lines 1526-1542.
- When source size exceeds old capacity, it destroys/reallocates and
  copy-constructs new objects, lines 1435-1444. Their Thumb is uninitialized.
- Within capacity it assigns existing slots and constructs any new suffix,
  lines 1448-1479. Initialized destination Thumb survives in assigned slots.
- Erase shifts elements with assignment before destroying the final element,
  lines 1769-1785. Instruction has user-declared copy construction,
  assignment and destructor, without a declared move overload
  (`src/libtriton/includes/triton/instruction.hpp:127-157`), so assignment
  retains the destination slot's Thumb during this shift.
- Reallocation during append copy-constructs retained objects,
  STL vector lines 877-919. Those newly copied Thumb fields must not be read.

Proposed Rust container operations must retain defined assignment behavior:

1. Construction and clone copy Instructions with the existing clone policy;
   never move a supplied vector directly if the API claims native copying.
2. Explicit assignment calls `Instruction::assign_from` on overlapping slots,
   truncates excess destination slots, and clones appended source elements.
   New objects safely initialize Thumb false. Rust allocation capacity is
   not a native compatibility promise. Native cases reading retained Thumb
   must deliberately stay within an explicitly reserved native capacity;
   native reallocation cases must never read it.
3. `remove` must shift through `assign_from`, then pop the last element.
   `Vec::remove` would move source Thumb into the destination slot and would
   fail the defined initialized-destination native behavior. One safe
   implementation uses `split_at_mut(i + 1)` for successive indices and
   assigns the next element into the left slice's final element.
4. `add` clones the input before reserving or pushing, computes the new address
   from the current final instruction and appends. Native `add` allows its
   source reference to point into the same block because it first snapshots
   it locally (`basicBlock.cpp:41-46`). Rust callers cannot simultaneously
   hold a mutable block and an immutable member borrow; a facade can clone
   the indexed source to a local value before invoking the public add API.
5. Expose the actual instruction vector through a documented mutable accessor
   if preserving the C++ reference capability. External arbitrary Vec
   operations have Rust move semantics; only container operations should
   claim the explicitly characterized native copy/assignment behavior.

Instruction copies contain independent value metadata/operand collections but
retain shared AST/expression ownership. Native fields use SharedAbstractNode
and SharedSymbolicExpression (`instruction.hpp:77-90,121-125`), and `copy`
copies those containers (`instruction.cpp:81-95`). Use existing verified
Instruction cloning instead of deep-copying graph nodes. Mutating copied
scalar metadata should remain independent; mutation of shared anchored
expression/node state should remain visible in both copies. Existing
ADR-029 pointer-tie iteration boundaries still apply.

## Later Context overloads and partial mutation

Context block decoding guards architecture before delegation, including an
empty block (`src/libtriton/context/context.cpp:512-515`). Architecture
decoding validates CPU then loops over live block elements, assigning current
cursor before decoding and advancing by the decoded size
(`src/libtriton/arch/architecture.cpp:243-251`). A failing later instruction
therefore leaves preceding instructions decoded, the failing instruction's
new address and any incremental decoder changes committed, and following
elements untouched. There is no rollback. Memory is not fetched by this
overload; it decodes each existing opcode buffer.

The memory/filter overload checks the filter pointer, performs first-byte
defined check, fetches 16 bytes, decodes and copies an instruction, advances
cursor, then calls the filter (`architecture.cpp:274-289`). The filter sees
the mutable result vector and may change it; the already advanced local
cursor does not recompute from later vector edits. Empty memory produces no
filter call. The one-address overload uses `ret.back().isControlFlow()` as
its stop rule (`architecture.cpp:293-294`), so the terminating instruction is
included. Context guards architecture first for both overloads
(`context.cpp:524-532`). These are later units; independent BasicBlock
planning should not imply filter or execution support.

## Proposed characterization matrix

- Empty/default/vector/copy construction, copy assignment and self-assignment;
  both endpoint errors; zero/one/many-element printing without trailing newline.
- Noncontiguous and duplicate supplied addresses to distinguish constructor
  copying from sequential `add`; out-of-range removal including u32::MAX.
- Zero/full-u32 sizes, addresses near u64::MAX and wraparound; last start versus
  last next address; removal and direct live-vector reorder without rebasing.
- Add from first/middle/last source slots in the same native block, with and
  without forced reallocation; inspect every defined field but never copied
  native Thumb.
- Explicitly reserve native capacity and initialize every destination Thumb
  after final construction; test equal/shrinking/growing-within-capacity
  assignment and first/middle/last erasure. These rows may safely query Thumb.
  Reallocation rows must omit Thumb entirely, rather than read then normalize.
- Full scalar/opcode-tail/operand/effect snapshots and anchored graph identity
  after construction/add/copy/assignment/remove. Reuse the existing
  `MemoryFixture::snapshot_defined` serializer
  (`rust/memory-disassembly-planning/native/observe.cpp:152-186`), which never
  calls native `isThumb` on its copied input. Its assignment into the retained
  scratch Instruction preserves scratch Thumb and leaves all observed defined
  fields intact. Keep the original serializer bytes frozen.
- Independent source/destination metadata edits and shared anchor/expression
  edits to distinguish vector value copying from shared graph ownership.
- Direct Rust tests assert copied-false policy separately from native exact
  replay and assert initialized destination-slot retention on remove/assign.
  No giant allocation, allocator-message or arbitrary graph-lifetime parity
  is implied by finite cases.
