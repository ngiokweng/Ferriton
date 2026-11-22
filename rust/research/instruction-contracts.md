# Native Instruction and OperandWrapper contracts

Research checkpoint: 2026-11-21. Primary source is the sibling Triton checkout
at `0ff0315021c416995e169334b25eb84f818caaeb`. Triton paths below are relative to
`../Triton/src/libtriton/`, except the explicitly named original test file.
This is source research for a bounded native planning checkpoint, not a Rust
implementation or evidence of instruction execution.

## Dependency closure and scope

`Instruction` stores architecture metadata, a fixed opcode buffer, operand
values, five sets of `(architecture value, shared AST)` pairs, an undefined
register set and an ordered vector of shared symbolic expressions
(`includes/triton/instruction.hpp:48-125`). The native model has no
SymbolicEngine, PathManager, Context, callback or solver member. Its own
operations can therefore be characterized directly after the shared graph,
expression and MemoryAccess model exists. Full instruction *processing* is a
later engine/IR/ARM integration unit.

`OperandWrapper` is a tag plus **three simultaneous payloads**, not an ordinary
sum type (`includes/triton/operandWrapper.hpp:38-50`). The existing decoded
operand enum is a snapshot API; it does not replace this native mutable object.
The production data closure already supplies `Register`, `Immediate`, complete
`MemoryAccess`, `NodeHandle` and `ExpressionHandle`. Keep the new shared model
beside those definitions, avoiding a crate cycle. No registry dependency or
verified drop-in Instruction/OperandWrapper replacement is proposed. Existing
std containers are a partial fit because native ordering and identity require
the rules below; the Python/native observation seam stays verification-only.

## Instruction metadata and native quirks

| Contract | Primary source |
| --- | --- |
| Default address, size, type, thread ID and flags are zero/false; architecture/prefix/condition are their INVALID values; all opcode bytes are zero. | `arch/instruction.cpp:20-37` |
| Opcode capacity is **16 bytes**. `setOpcode` rejects larger inputs before modifying state, copies only the requested bytes, updates size and retains the old tail. Zero length is accepted with a valid pointer. | `includes/triton/instruction.hpp:62-65`; `arch/instruction.cpp:139-144` |
| Constructor overloads delegate to default construction then set opcode and optionally address. | `arch/instruction.cpp:40-49` |
| Address and thread ID retain full u64/u32 values; next address wraps u64 addition of current address and size. | `arch/instruction.cpp:104-125` |
| `setSize` retains any u32 without validating opcode length; `setType` retains any u32 independently of architecture. | `arch/instruction.cpp:302-309` |
| Architecture, prefix, condition and flags are independent setters; disassembly is a length-aware native string. | `arch/instruction.cpp:297-344,504-515` |
| Formatting is lower-case hexadecimal `0xADDR: TEXT`, with `<not disassembled>` only for an empty string. | `arch/instruction.cpp:548-551` |
| Value copies own independent containers/strings and share AST/expression pointers. Copy/assignment transfers architecture and undefined-register state, but **omits Thumb**. | `arch/instruction.cpp:52-54,68-101` |
| Assignment preserves the destination's Thumb flag. Native copy construction does not initialize Thumb, so observing that field before explicitly setting it is outside the defined contract. | `arch/instruction.cpp:52-54,74-101`; `includes/triton/instruction.hpp:113-114` |
| `clear` resets the listed flags, scalar values, disassembly, opcode and ordinary effect/operand/expression containers, but **retains architecture, Thumb and undefinedRegisters**. | `arch/instruction.cpp:519-545` |
| Destruction explicitly releases AST/expression access containers before ordinary container destruction (source issue #828). | `arch/instruction.cpp:57-65` |

Do not derive an ordinary all-field `Clone`/reset and accidentally repair these
quirks. A safe Rust copy may initialize a previously indeterminate Thumb field,
but it must not advertise equivalence for the native uninitialized read. The
defined copy tests set Thumb before observing it; assignment tests instead
assert that the destination value survives.

Reading the 16-byte physical opcode buffer is defined independently of
`getSize()`. Reading `getSize()` bytes after setting it above 16 is not defined:
the native Python wrapper does exactly that in
`bindings/python/objects/pyInstruction.cpp:319-323`, so it must not be used for
that fixture. Observe a bounded physical-buffer view and the full size field
separately. Replacing arbitrary native size metadata with a 0..16 invariant
would also change the contract.

## Effect sets: key, identity, order and removal

The five insertion methods are plain set insertion and accept a null AST
without validation (`arch/instruction.cpp:202-204,219-221,236-238,253-255,270-272`).
Store nullable AST handles if this native domain is included; null is not a
new throw site. Each value is copied, and a non-null AST remains strongly
owned/shared without creating an AST parent edge. Later mutation of the
original operand value does not mutate its stored copy; shared node mutation
is visible through every owner.

The pair comparator first uses the native value's `<`, then compares shared
pointer addresses when the first keys are ordering-equivalent. This is visible
in the pinned build toolchain's primary implementation:
`C:/Program Files (x86)/Microsoft Visual Studio/18/BuildTools/VC/Tools/MSVC/14.51.36231/include/utility:581-582`
implements lexicographic pair comparison; `include/memory:1927-1929` implements
shared_ptr `<` through `.get()` pointer comparison. This is pointer order, not
AST hash/evaluation/structural order, expression ID, allocation sequence or
shared_ptr control-block `owner_before` order.

Native first-key rules must be reused:

| Value | `<` rule | Equality/query distinction | Source |
| --- | --- | --- | --- |
| Register | Register ID only. | Equality is ID only, but overlap additionally checks matching parents and intersecting bit endpoints. Same ID/different metadata can be ordering-equivalent. | `arch/register.cpp:86-101,137-139` |
| Immediate | Two-step wrapping u64 combined hash of value and byte size. | Equality compares value and size. Hash equivalence is not a general equality proof. | `arch/immediate.cpp:178-183,192-206` |
| MemoryAccess | Two-step wrapping u64 combined hash of address and size only. | Equality also compares register/immediate/PC-relative metadata, ignoring LEA. Different metadata may share the same ordering key. | `arch/memoryAccess.cpp:217-234,243-257` |

The same first key and the same AST pointer deduplicate even when a new value
snapshot has changed other metadata. Equal-looking **distinct** AST handles
coexist. Distinct native-key hashes have a reproducible order; tied keys with
distinct node pointers have allocation-dependent iteration. Null and non-null
nodes also need separate membership probes.

This creates a real scope decision for the eventual public Rust accessor:
exact cross-process ordering of tied native pointers cannot be promised from a
stable Rust handle ID. Do not silently sort/canonicalize the recording or call
it equivalent. Characterize cardinality, key equivalence, first-inserted value,
membership, identity, removal and repeated native iteration explicitly; report
the order risk. A concrete plan can propose a bounded API/domain that excludes
comparison of pointer-dependent tie order, or request acceptance of specified
Rust tie ordering before implementing the full ordered accessor. Unique-key
ordered cases remain exactly comparable without normalization.

Removal deliberately uses a coarser rule than insertion:

- Load/store removal erases **every** pair with matching address, ignoring
  memory size, LEA, metadata and node identity
  (`arch/instruction.cpp:207-233`).
- Register read/write removal erases every matching register ID
  (`arch/instruction.cpp:241-267`).
- Immediate removal erases every matching numeric value, ignoring size and
  node identity (`arch/instruction.cpp:275-284`).
- Undefined-register insertion/removal is ID-ordered native set insertion/erase
  (`arch/instruction.cpp:287-294`; `arch/register.cpp:137-139`). The original
  first inserted register snapshot survives later equivalent insertion.

Native getters expose mutable containers
(`includes/triton/instruction.hpp:178-194`) and the operand/expression vectors
are public (`:121-125`). A bounded Rust API should state whether it includes
direct container edits; snapshots alone do not preserve native mutation APIs.
At minimum provide characterized insertion, removal, clear, vector mutation
and retained-handle operations without exposing mutable ordered-set keys.

## Queries, expression writeback and ownership

`isReadFrom` uses exact Immediate equality, MemoryAccess overlap or Register
overlap according to the OperandWrapper tag
(`arch/instruction.cpp:410-445`). `isWriteTo` checks memory/register overlap;
immediates always return false (`:448-479`). Reuse the existing native overlap
rules, including u64 end-address wrapping for memory
(`arch/memoryAccess.cpp:131-134`), rather than generic interval arithmetic.
`isMemoryRead/Write` checks only the corresponding set's non-emptiness, even if
an entry has a null AST (`arch/instruction.cpp:396-407`).

`addSymbolicExpression` rejects a null **expression**, then writes the current
formatted instruction and its address to that shared expression before
appending (`arch/instruction.cpp:358-364`). Adding the same expression to a
second instruction changes metadata seen through the first instruction. The
ordered expression vector allows duplicate handles. It is not deep-copied on
Instruction copy/assignment. A non-null expression with a null root remains a
defined input: writeback touches no root, and `isSymbolized()` returns false
(`engines/symbolic/symbolicExpression.cpp:266-279`).

`setTaint(bool)` sets the independent cached flag; zero-argument `setTaint()`
only changes it to true if any expression is tainted, so true is sticky until
explicitly cleared (`arch/instruction.cpp:343-355`). `isSymbolized()` instead
queries shared expression roots on every call (`:387-393`). Merely inserting a
symbolic AST into an effect pair does not make the instruction symbolized.
Changing expression taint does not automatically update the instruction flag.

Exercise strong ownership and eventual release via copied instructions,
operand MemoryAccess LEA, every effect set, expression vector, expression root
replacement, external returned handles, assignment and `clear`/destruction.
Retain the existing context anchor/garbage policy; strong external owners must
not appear as AST parents. Use the existing iterative release on a 20,000-deep
graph and 256 KiB stack in the eventual pure consumer.

## OperandWrapper: preserve inactive state

Constructors select `OP_IMM`, `OP_MEM` or `OP_REG`, copying only that supplied
payload and default-constructing the other two
(`arch/operandWrapper.cpp:16-31`). All mutable and const payload getters return
the stored field without checking the tag (`:47-74`). Payload setters replace
only the named field and **never change the tag** (`:77-89`). Copy/assignment
copies all three active/inactive payloads plus tag (`:34-39,140-146`). Thus an
Immediate-tagged object may own a MemoryAccess LEA AST in its inactive memory
field, and changing that inactive field must neither alter displayed active
value nor release it prematurely on a copy.

Size/bit-size/high/low dispatch only on tag (`:92-137`). Equality first checks
tag and then the matching payload (`:149-160`); inequality negates it
(`:163-165`). Ordering first compares tag, then the matching native value order
(`:168-182`). Formatting uses only the selected payload (`:185-194`). Inactive
payload differences therefore do not affect these queries, while still
affecting subsequent inactive getters, copies and ownership.

## Errors and defined native domain

Two native throw sites are reachable through valid public construction:

1. `Instruction::setOpcode(): Invalid size (too big).`
   (`arch/instruction.cpp:141`), also reachable through opcode constructors.
2. `Instruction::addSymbolicExpression(): Cannot add a null expression.`
   (`arch/instruction.cpp:360`). Assert error atomicity for the instruction and
   pre-existing expression metadata.

Instruction has two invalid-operand query errors (`:441,475`), and
OperandWrapper has seven invalid-tag query/compare/format errors
(`arch/operandWrapper.cpp:98,110,122,134,158,180,191`). They are unreachable via
its three public constructors, payload setters, copies and assignment: there
is no default/invalid constructor or public tag setter
(`includes/triton/operandWrapper.hpp:52-117`). Do not fabricate invalid tags by
layout writes, pointer corruption or private-member hacks just to satisfy
coverage. Report these unreachable sites explicitly to gate/plan consumers.

Use valid enum constants, valid pointer-backed opcode inputs, finite acyclic
native-defined graphs, normal allocation, and the previously accepted native
UTF-8/embedded-NUL string domain. Exclude uninitialized copied Thumb reads,
out-of-bounds opcode reads, invalid enum/layout mutation, dangling pointers,
cycles, allocation failure and invalid UTF-8. Directly injecting a null
expression into the public vector followed by `setTaint()` or
`isSymbolized()` dereferences null (`arch/instruction.cpp:350,389`); this is
outside the defined domain, unlike the explicitly checked null append.

## Characterization and eventual verification matrix

| Area | Required native observations before Rust implementation |
| --- | --- |
| Metadata/buffer | Default and three constructors; all opcode lengths 0..16 and 17+ errors; shorter replacement retains physical tail; full-u32 size/type/thread and u64 address boundaries; wrapped next address; every valid ARM condition and prefix metadata; independent flags; UTF-8/NUL/empty/long disassembly and formatting. |
| Copy/assignment/clear | Independent scalar/container copies with shared AST/expression identity; source/destination/self assignment; destination Thumb retained; copy Thumb explicitly set before read; clear retains architecture/Thumb/undefined set and releases listed owners. |
| Effects | Each of five sets: empty/nonempty, same key+same node dedup, distinct nodes coexist, null node, same ordering-key/different metadata, hash collisions where constructible, exact unique-key order, all coarse removals, clear and staged owner release. Explicitly separate unresolved pointer-dependent tie iteration. |
| Expressions/taint | Null append error and atomicity; duplicates, insertion order, shared writeback across instructions, root-null expression, dynamic root replacement/symbolization, sticky and explicit taint updates, independent copied vectors/shared entries. |
| Operands/queries | All three constructor tags, all active/inactive payload getters and setters, copy/assignment/self-assignment, inactive LEA ownership; native equality/order/format; immediate equality versus coarse erase; ARM register alias/parent/range overlap; memory overlap/wrap boundaries. |
| Retention | Every prior AST/path/numeric corpus exact; original-source pin and fingerprints; old production sources/manifests/lockfiles/bindings/recordings/reports untouched in planning; new source/test inventory and reproducible native build. |
| Implementation checkpoint | Bridge/record first; one shared source and generated thin facade; focused Rust tests; exact recorded diff, all required gates/shadow modes and bridge benchmark; pure typed standalone consumer/deep-small-stack release; locked workspace checks; no runtime original fallback. |

Original `../Triton/src/testers/unittests/test_instruction.py:14-23` constructs
its fixture by executing x86 ADD. Do not claim that processing fixture or the
full suite is covered by direct native metadata tests. Architecture-independent
method bodies such as constructor (`:99-109`), address (`:25-38`), empty memory
(`:40-45`), flags/thread/size/disassembly getters (`:52-97`) can be run unchanged
with a documented direct-native replacement fixture supplying the same observed
metadata. The negative Python addresses in `test_address` also require the
wrapper's unsigned-conversion behavior, which is transport behavior separate
from native u64 setters. List exactly which methods and substitutions are run;
the x86-specific opcode/register/expression expectations remain reference tests
unless explicitly supplied and distinguished from execution coverage.

This research introduces no normalization, tolerance, intended bug fix or
production implementation. The pointer-dependent ordered accessor remains a
concrete plan/approval issue, not an implicit relaxation of existing exactness.
