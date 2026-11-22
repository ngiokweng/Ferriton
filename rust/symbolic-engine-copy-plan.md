# SymbolicEngine copy construction and assignment

ADR-044 completes the native planning checkpoint following the ADR-043
register-removal implementation. The proposed next unit is the callback-free
copy/assignment contract of ARM32 and AArch64 `SymbolicEngine`, including its
now-implemented register, byte-memory, aligned-cache, array and path owners.
Implementation approval is pending. No Rust bridge or production change is
part of this checkpoint.

## Native evidence

The observer links the existing Triton DLL at commit
`0ff0315021c416995e169334b25eb84f818caaeb`. It exercises 31 native scenarios,
ten identical executions each, with 251 observation rows and 973 independent
contract checks per complete pass. Twelve malformed requests have stable
adapter results. The fixtures cover both ARM targets, an AArch64 `w0` view,
cross-architecture assignment in both directions, independent counters,
expired weak entries, live handle identity, source-engine destruction, path
ownership, mode/context adoption and three array-assignment combinations.

The [native checkpoint](symbolic-engine-copy-planning/README.md) contains the
reproduction commands. Its [validation](symbolic-engine-copy-planning/validation.json)
records fresh exact native and Rust replays of all 24 retained adapters:
31,287/31,287 cases on each side. All 1,556 preexisting files in the planning
baseline and all 39 prior source-lock entries retain their hashes. The pinned
original's tracked worktree is clean and its full preexisting status is
preserved.

## Recorded contract

| Operation | Required behavior |
| --- | --- |
| Copy construction | Copy both counters and the weak variable/expression maps into independent containers. Copy the register vector, byte map, aligned cache and path vector into independent containers retaining their shared objects. Copy the current array expression handle too. Retain the source architecture pointer, modes, AST context and callback pointer. This unit registers no callbacks. |
| Shared expression and variable identity | Metadata and variable-value updates remain visible through both copies. Variable-value synchronization reaches the shared concrete CPU. Concretizing or replacing a slot in one copy leaves the other copy's slot intact. |
| Memory copies | Byte and aligned-cache entries share expression objects initially. Array copies share the current STORE/REFERENCE root initially; a later write replaces only the writing engine's root. Previously retained reads keep their native snapshot/live-variable behavior. Clearing one copy does not clear the other's memory containers. |
| Independent counters | After copying, each engine can allocate a distinct variable or expression with the same next numeric ID. Equal-width variable names can resolve to the same node in the shared AST context. Registry removal and weak-entry sweeping remain local to each engine. |
| Lifetime | The copied strong register/memory owners keep expressions and variables alive after the source engine is destroyed, while the separately borrowed native CPU remains alive. Clearing the copied owners exposes expired weak entries. An expression lookup erases its expired entry; variable ID lookup leaves its dead entry until a snapshot sweep. |
| Path state | Path metadata and the path vector are copied independently; predicate nodes remain shared. Updating a symbolic variable changes both predicates' cached evaluations. Changing a copied path comment or clearing its vector does not change the source metadata/vector. |
| Assignment | Replace counters, weak registries, register/byte/aligned containers, inherited path state, modes, AST context and borrowed CPU pointer with the source state. Release replaced destination owners. **Preserve the destination's current array expression handle:** native `operator=` omits `memoryArray`. |
| Self-assignment | Preserve containers, counters and identities, including the current array root. |
| CPU/context adoption | After assignment, symbolic-variable updates synchronize the source CPU, including when the destination previously used the other ARM architecture. The destination's old concrete CPU stays unchanged. Both inherited PathManager and memory operations adopt the source modes/context. |

### Array assignment is different from copy construction

The omission of `memoryArray` is observed through public reads and writes,
not inferred only from source text:

- With a populated source and an empty destination root, assignment copies the
  source byte table but leaves the destination root empty. Its first array
  read creates a new zero array and consumes the next copied expression ID.
  It reads `0x0000` where the source still reads `0x2211`.
- With both roots populated, the destination keeps its old `0x8877` array,
  even though the byte table and weak registry now come from the `0x2211`
  source. The retained array can have the same numeric ID as a different
  expression in the copied registry. The observer checks object identity
  separately from ID equality.
- With an empty source root and a populated destination root, assignment
  preserves that old array even though the copied byte table is empty and
  copied counters have moved backward relative to its old history.
- Updating the source memory variable to `0x4433` changes the source array
  read, but not the preserved destination array. A subsequent destination
  low-byte write produces `0x88aa` from the old populated root, or `0x00aa`
  from the newly initialized empty root. Concrete writes reach the source
  CPU; the destination's former CPU memory remains `0x8877`.

The proposal preserves these behaviors exactly. No intentional difference or
bug fix is accepted by this planning checkpoint.

## Proposed single implementation unit

1. Place the frozen adapter in `rust/reference/symbolic_engine_copy.py`, with
   its native observer still used only for characterization. Run
   `rust-anything bridge` to generate a dedicated PyO3 unit and `record` all
   43 frozen inputs, including the twelve invalid requests, before production
   edits. Keep the existing 24 reference adapters and recordings intact.
2. Keep `SymbolicRegistry::clone()` as copy construction: it copies the array
   handle as well as the other existing state. Add an explicit typed
   `SymbolicRegistry::assign_from(&mut self, source: &Self)` that copies the
   source state while retaining the receiving registry's `memory_array`.
   Use the existing graph, handle and PathManager implementations; avoid a
   second engine model.
3. Update the existing verification dispatcher for `engine_assign` to call
   the explicit assignment operation rather than insert a full clone. Keep
   the observer's CPU handle aliased to the source after copy/assignment.
   Handle self-assignment through the existing safe snapshot/identity
   boundary, without constructing aliased Rust mutable references.
4. Preserve ADR-034's typed CPU contract: the AST core takes `RegisterState`
   or `MemoryState` arguments and owns no CPU borrow. Binding-free callers
   must retain/pass the source CPU for the copied/assigned engine state; the
   observer verifies native pointer adoption with the same shared CPU owner.
   Do not clone physical CPU contents or add raw CPU pointers to the core.
5. Add focused binding-free ARM32/AArch64 tests for independent containers,
   shared handles, aliases, retained array assignment, colliding IDs,
   context/mode adoption, self-assignment and release after source-engine
   destruction. Exercise long existing STORE/REFERENCE histories and
   replacement/drop on the existing 256 KiB stack boundary. Keep JSON and
   Python outside the production implementation.
6. Build, exact-diff, benchmark, shadow in all four modes and gate the new
   unit. Rebuild affected shared-source facades, recheck every retained case
   and directly affected gate, and run locked workspace fmt/check/clippy/
   tests/release. Report any benchmark regression and stop at that unit's
   implementation checkpoint. A new unit is complete only after its gate
   passes.

## Source references and risks to review before coding

Paths below are relative to the pinned Triton checkout. The full selected
source inventory is hashed in the planning evidence.

| Source | Risk or rule |
| --- | --- |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:23-64` | Constructor initialization, architecture-sized register storage, and copy construction including the current array root. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:67-94` | Destructor release and assignment field list; assignment deliberately must reproduce the observed omission of `memoryArray`. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:101-163` | Register/byte/array concretization operates on each receiving engine's containers and current root. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:369-426` | Independent copied counters, lazy array creation and weak expression registration. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:450-529` | Missing/expired lookup errors and local cleanup of weak registry entries. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:583-659` | Symbolization establishes strong memory/register owners and variable/context identity. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:1170-1212` | Memory assignment appends to the receiving root and synchronizes the borrowed CPU. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:1311-1338` | Variable update resolves the receiving context by name and writes the adopted CPU. |
| `src/libtriton/engines/symbolic/pathManager.cpp:20-35` | Paths copy by value while AST/mode owners are shared or adopted. |
| `src/libtriton/engines/symbolic/symbolicSimplification.cpp:166-180,317-320` | Both simplification copy paths adopt the source architecture and callbacks. Callbacks stay null in this unit. |
| `rust/ast-foundation-unit/src/port.rs:1040` | Current derived `Clone` is the appropriate construction operation, not native assignment once a destination array root exists. |
| `rust/ast-foundation-unit/src/port.rs:6694-6720` | Existing verification copy/assignment dispatch aliases the CPU but currently replaces the whole registry with a clone. Update only the assignment branch's semantics. |

Keep allocation identity distinct from IDs, preserve weak-map cleanup timing,
and retain native release order where it affects graph ownership. Do not
normalize the retained destination root into the newly adopted context. All
map observations are sorted for deterministic comparison; raw unordered-map
iteration is not a new cross-platform promise.

## Analyzer, dependency fit and order

`rust-anything analyze` reports one package (`adapter`), one ready unit,
`symbolic_engine_copy.py`, at wave 0, and that same unit as `start_here`.
This is the project's next bounded unit within wave 3a. It has one bridgeable
export (`scenario`) and uses PyO3. There are no analyzer `keep` or `blocked`
units and no reported external dependency with fit `none` or `unknown`.

Read the reported risks at `symbolic_engine_copy.py:45-47`: exception handling
and dynamic input typing belong to the JSON request boundary. The reported
unordered iteration is the set comparison used to validate request keys; it
does not emit result ordering. The native oracle is an explicit test-only
DLL dependency loaded through stdlib `ctypes`, not a missing production Rust
crate. The proposed production code reuses existing Rust maps, `Rc`/`Weak`,
PathManager, AST and CPU traits; no new crate is proposed.

After this unit, characterize remaining native memory-area overloads,
callbacks and taint as separate boundaries before instruction semantics.
Those later units, cross-architecture assignment of a populated old array,
callback reentry, solvers, LLVM and ARM instruction execution are outside
this proposal. The retained native CPU owners must outlive all engine uses;
the plan does not reproduce undefined behavior from dangling pointers.

## Approval checkpoint

Claim `codex-symbolic-engine-copy-plan-2026-11-22` completes the plan and native
evidence only. Review the single implementation unit above, including
preservation of the native array-assignment omission, before bridge/record or
Rust implementation. The rust-anything skill requires approval of the plan
and first unit at this checkpoint.
