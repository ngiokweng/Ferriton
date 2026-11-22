# Native Instruction / OperandWrapper implementation proposal

Native planning checkpoint: 2026-11-21, ADR-028. Pinned Triton source/DLL:
`0ff0315021c416995e169334b25eb84f818caaeb`. This proposes one bounded Rust unit;
it does not start its implementation or claim instruction execution.

## Scope and dependency order

Port the common native `Instruction` data/effect contract together with
`OperandWrapper`. Reuse the already implemented `MemoryAccess`, register and
immediate values, AST handles, expressions, and modes. These dependencies exist
in the shared source and its binding-free core; neither PathManager nor
SymbolicEngine, TaintEngine, Context, a decoder, solver or ARM instruction
semantics is required to exercise these native data methods.

Use the established shared-source pattern: add the coupled data objects and
verification operations to `rust/ast-foundation-unit/src/port.rs`, compiled by
the existing `ferriton-ast-foundation-core`. Generate a thin
`rust/instruction-unit` facade from `rust/reference/instruction.py` after
approval. Keep generated wrappers tool-owned. No second graph, circular Cargo
dependency, new registry crate or fallback to original code is proposed.

This is the only next implementation unit. PathManager/symbolic state follows
its own native characterization and plan, then taint/callbacks/Context, IR and
ARM execution. The completed 55-kind graph and PathConstraint remain unchanged
prerequisites, not evidence that execution engines are already ported.

## Measured analysis and dependency fit

[analysis.json](instruction-planning/analysis.json) finds one package with 16
Python observation units, all wave 0, no keep/blocked/UI units or parse errors.
Its `start_here` order begins numeric, concrete CPU, instruction and array;
instruction is the only new unported adapter. The remaining suggested units
already have exact ports. This is an adapter inventory, not C++ engine coverage.

The analyzer labels `triton` and the native oracle modules, including
`-instruction-oracle`, as crate fit `unknown`. They are pinned verification
infrastructure, not production dependency proposals. There is no verified
drop-in Rust crate for Triton's Instruction contract. Port these application
methods using std containers plus the existing verified value/graph types.
Preserve native value comparison/hash rules; a generic numeric key or ordinary
Rust `BTreeSet<(Operand, NodeHandle)>` does not automatically match them.
Solver/LLVM fit remains unresolved and outside this unit. Original Python
tests/scripts and x86/RISC-V execution remain reference/test material.

## Native risks and proposed API boundary

Read the [primary-source research](research/instruction-contracts.md), notably:

- `../Triton/src/libtriton/arch/instruction.cpp:20-46,137-149,289-332` and
  `includes/triton/instruction.hpp:63`: a 16-byte physical opcode buffer;
  opcode replacement writes only its prefix, retaining the tail. Size metadata
  is independently full-u32, not restricted to 16. Next address wraps as u64.
  Expose a bounded byte-buffer view plus independent size; never read arbitrary
  size bytes beyond the native allocation.
- `instruction.cpp:74-101,519-545`: assignment copies all listed fields but
  preserves the destination's Thumb value. `clear()` preserves architecture,
  Thumb and undefined registers. The copy constructor leaves Thumb
  indeterminate: that native read is excluded. Native copy fixtures explicitly
  call `setThumb` before any observation; safe Rust may initialize that otherwise
  undefined field, with no equivalence claim for an uninitialized native read.
- `instruction.cpp:202-286`: five effect sets copy operand values and share
  nullable AST handles. Deduplication uses native first-key ordering equivalence
  plus AST pointer identity, not operand equality or structural AST equality.
  Keep the first operand snapshot. Removal matches memory address only,
  register ID only or immediate numeric value only. Undefined registers use ID.
- `instruction.cpp:343-365,387-393`: computed taint is sticky OR; explicit
  `setTaint(false)` can clear it. Symbolization is a live expression-root query.
  Appending a non-null expression writes instruction address and formatted
  disassembly into that shared expression, then appends, including duplicates.
  Reusing it across instructions mutates all owners' observations. Null append
  is an exact error and leaves prior state unchanged. A non-null expression
  with no AST is accepted and remains non-symbolized.
- `instruction.cpp:410-479`: read/write queries use immediate equality or
  native memory/register overlap, with the existing wrapping address and
  parent/range rules. Immediates are never written.
- `arch/operandWrapper.cpp:16-89,92-194`: retain a tag and all three payloads,
  including inactive payloads. Setters do not change the tag. Every getter,
  copy and assignment preserves inactive state/ownership; selected payload
  alone determines formatting, size, equality and ordering.

Proposed typed model: private-field `OperandWrapper` with an explicit tag,
Immediate/MemoryAccess/Register snapshots, payload getters/setters and native
query/comparison semantics; `Instruction` with scalar metadata, the fixed
buffer, independently copied operand/effect collections and a shared-expression
vector. Fallible operations return exact error text. Provide read-only views
and explicit mutation methods for the characterized collection operations.
Clone/copy metadata and containers independently while retaining shared graph
identity; `assign_from` follows native destination-Thumb behavior.

### Pointer-dependent effect order requires explicit plan approval

C++ pair-set comparison uses native operand `<` first and raw AST pointer `<`
second, verified against this build's MSVC `utility` and `memory` headers.
Equal first keys can include different native values: for example memory
`(address=1,size=64)` and `(address=2,size=1)` have the same wrapped hash;
immediates with those `(value,size)` pairs collide too. Sorting by a stable Rust
handle, node hash, allocation sequence or insertion order would not reproduce
native raw pointer iteration across processes.

The proposed bounded API preserves exact first-key group order, membership,
cardinality, first-inserted metadata, same-handle deduplication, null membership,
and removal. Within one first-key group, native pointer-dependent order is
**excluded from the equivalence contract**; expose it as an unordered member
collection. Unique-key ordered access remains exact. This is a proposed scope
decision requiring approval, not an already accepted normalization or a hidden
behavior fix. A later demand for the full native ordered accessor requires a
separate decision.

The observation seam traverses native sets and projects members of each tied
group into labelled-handle order for a deterministic membership observation.
`coverage.json` documents this projection. It does not record or promise the
native pointer sequence, and Rust must still match all recorded values exactly.
Tied-member observations require distinct live labels; owner-release fixtures
use singleton groups after labels are dropped. This is an observation limit,
not a proposed restriction on production handle ownership.
No recorded mismatch, tolerance, or `known-diffs` waiver is proposed.

The defined domain retains valid native enum constants, valid opcode storage,
finite acyclic graphs, normal allocation and accepted UTF-8/NUL metadata.
Exclude copied-Thumb uninitialized reads, out-of-bounds buffer reads, fabricated
invalid operand tags, dangling pointers, cycles, allocation failure and invalid
UTF-8. Null effect ASTs are defined and included; injecting a null expression
directly into the public vector and subsequently dereferencing it is excluded.

## Native evidence completed before Rust changes

[Validation](instruction-planning/validation.json) records 1,003 native
scenarios, 22,568 operations per run, and ten identical executions of every
observation. Independent assertions check default/overloaded constructors,
all opcode sizes 0..16 and size-17 failures, retained buffer tails, full-u32/u64
boundaries, every valid condition/prefix/architecture metadata enum, all 128
flag combinations, UTF-8/NUL strings, clear/assignment omissions, five effect
sets, real native-key collisions, coarse removal, overlap and comparison rules,
shared expression writeback, sticky/live state, mutation and staged ownership.

All 512 widths and all 55 actual native AST kinds in each of the three
representations are held through effects/expressions/copies. Native copy's
Thumb is explicitly initialized before reading. Two reachable Instruction
throw sites are hit exactly: oversized opcode and null expression append.
Four existing SymbolicExpression absent-root getter errors are retained in the
defined null-root fixture. Two Instruction invalid-tag query sites and seven
OperandWrapper invalid-tag sites are unreachable via valid public construction;
do not forge private tags to make a coverage counter green.

Nine unchanged method bodies from the original `test_instruction.py` run twice
through direct native getters. Their original x86-processing `setUp` is
explicitly substituted with native constructors and data setters; disassembly
text is supplied, not decoded. Constructor tests dispatch real native overloads.
The full original suite, register/flag execution, Context and x86 processing
are not claimed. [original-tests.json](instruction-planning/original-tests.json)
lists the exact methods and fixture boundary.

The extended seam replays all 9,792 prior AST/path recordings byte-for-byte:
foundation 879, bitvector 3,227, transform 2,081, predicate 1,554, statement 994,
array 166 and path constraint 891. Numeric recording/gate evidence is preserved,
not freshly measured through this unrelated seam. Original pin/worktree, the
DLL, 39 existing source-lock hashes and 24 selected source/test fingerprints
are checked. The 894-artifact baseline preserves all prior production sources,
manifests, lockfiles, bindings, recordings, native seams and reports; only named
checkpoint/index documents change.

## Required implementation checkpoint

After approval, bridge the one adapter, record generated edges plus the native
input corpus and original selected method calls **before** changing Rust. Add
types and verification operations only to shared `port.rs`, with a generated
thin facade and focused Rust tests. Retain exact values and all error atomicity.

Use the fingerprinted source-built
`../rust-anything/target/debug/rust-anything.exe` as documented by the previous
checkpoint. Its existing native `size_sources` accounting is required; include
the new native Instruction/OperandWrapper implementation in the appropriate
source inventory rather than comparing the shared model to a 26-line adapter.
Do not alter earlier source configurations, recordings or wrappers to waive a
check. Run build/diff/bench/shadow/gate; report exact counts and bridge timing,
and honor the benchmark verdict. Every gate check is required.

Require new and retained gates/diffs for foundation, bitvector, transform,
predicate, statement, array, path constraint and numeric. Run every shadow
mode and kill switch; locked workspace fmt/check/clippy/tests/release; the
native corpus and original selected methods on both backends. Add a standalone
typed binding-free consumer with no PyO3/JSON normal dependency, covering
mutable shared roots, inactive operand LEA, nullable effects, independent copy
containers, assignment/clear release, expression writeback and a 20,000-deep
graph's release on a 256 KiB stack from an empty directory.

Update the map/handoff and stop after this one unit passes its checkpoint.
Approval requested: this bounded Instruction/OperandWrapper implementation,
including the explicit pointer-order and native-defined-copy boundaries above.
