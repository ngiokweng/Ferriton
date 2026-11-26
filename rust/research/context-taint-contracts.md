# Context taint inspection and propagation contracts

Primary source is pinned Triton `0ff0315021c416995e169334b25eb84f818caaeb`.
Native paths below are relative to `oracle-native/triton-pinned`; Rust paths
are relative to `rust/`. No dependency or semantic replacement is required.

## Context ownership and guards

- `src/libtriton/context/context.cpp:1180-1361` delegates every taint engine,
  enumeration, query, setter, taint/untaint, union and assignment overload to
  the Context's existing engine after `checkTaint()`. The guard at lines
  216-219 fails with exactly `Context::checkTaint(): Taint engine is undefined,
  you should define an architecture first.` It precedes operand dispatch and
  any mutation, including a setter on an immediate or an invalid propagation
  destination. The return value of typed Context setters is the requested
  boolean, including an empty memory access (lines 1228-1239).
- `context.cpp:1069-1072` checks the symbolic engine, rather than the taint
  engine, before `getTaintedSymbolicExpressions()`. Its unconfigured failure
  is `Context::checkSymbolic(): Symbolic engine is undefined, you should define
  an architecture first.` (`context.cpp:202-205`).
- The native Context wrappers and the engine implementations below contain
  no concrete reads/writes, AST simplification or callback dispatch. Calling
  them from a callback observes and edits the same live owner without
  invoking callbacks recursively. Existing callback suppression and failure
  ordering belong to the surrounding caller; taint methods do not reset it.
  A callback that mutates taint then fails retains that mutation.

## Membership and query semantics

- `src/libtriton/engines/taint/taintEngine.cpp:46-60` exposes the byte-address
  set and resolves stored parent-register IDs through the owning CPU when
  enumerating registers. Both native containers are unordered. Compare their
  membership; sort only characterization output, not production semantics.
- `taintEngine.cpp:63-103` checks memory bytes in ascending u32 offsets with
  wrapping u64 addresses. A raw address/size query only checks those bytes.
  A MemoryAccess query also checks base, index and segment parent taint when
  `TAINT_THROUGH_POINTERS` is enabled, even when the access has zero bytes.
  No register validation or LEA recalculation is performed by this query.
- `taintEngine.cpp:98-114` keys register taint by the supplied parent ID.
  Register aliases therefore share taint. An immediate query is false.
  `taintEngine.cpp:119-204` changes only the relevant membership sets;
  an immediate setter is false, other setters return their requested flag.
  Plain setters do not change existing symbolic-expression taint flags.

## Assignment, union and live expression flags

- `taintEngine.cpp:207-256` accepts register or memory destinations and
  immediate, memory or register sources. An immediate destination fails with
  `TaintEngine::taintUnion(): Invalid operands.` or
  `TaintEngine::taintAssignment(): Invalid operands.` before any mutation.
  Rust's existing OperandWrapper enum covers the supported native kinds;
  arbitrary corrupt discriminator values are outside that typed contract.
- `taintEngine.cpp:407-435,487-500,535-541` replaces register membership on
  assignment and preserves prior destination membership on union. Source
  memory uses the pointer-aware access query; immediates supply false.
  These operations do not synchronize a register expression's taint flag.
- `taintEngine.cpp:438-463,503-531` performs memory-to-memory membership
  updates in ascending order against the live source set. Assignment walks
  the source width, union walks the destination width; unequal widths and
  overlapping accesses retain that asymmetry. Pointer mode then queries the
  source access again after those writes and can taint the whole destination.
  Union's final destination query suppresses pointer taint.
- `taintEngine.cpp:260-315,333-388` updates existing destination byte-expression
  flags only after membership propagation. Missing byte owners are skipped.
  Memory assignment flags use final source byte membership; memory union
  flags use final source or destination byte membership. The loop covers
  destination width even when assignment propagated a different width.
  Pointer-only spread can therefore mark bytes while their expressions stay
  untainted. Shared array-root/byte owners expose the same changed handle.
- `taintEngine.cpp:545-566` retains the native comma-expression behavior:
  union into memory from an immediate or an untainted register leaves byte
  membership intact but returns false. The preceding expression pass uses
  that false return to clear destination byte-expression flags. A tainted
  register source marks the full destination and returns true. No IDs, ASTs
  or physical register/memory values are changed by propagation.
- `src/libtriton/engines/symbolic/symbolicEngine.cpp:510-531` enumerates live
  registered expressions whose own `isTainted` flag is true and removes
  expired weak registry entries. It does not infer flags from the current
  taint membership sets. Result ordering follows an unordered registry and
  carries no stable-order promise. Returned handles keep those expressions
  alive; later operations observe their live flags.

## Existing Rust parity and implementation boundary

`ast-foundation-unit/src/port.rs:1130-1381` already implements the membership,
pointer, overlap/width and two-pass flag rules above through TaintEngine.
`port.rs:2946-2974` implements weak cleanup and tainted-expression filtering.
These methods accept the owning CPU/registry explicitly, so Context wrappers
must supply its existing `Configured` fields; they must not clone engines or
create a separate registry. No core algorithm gap was found in this source
review; the new native corpus must establish integration parity.

The front-door gap is `arm-context-core/src/lib.rs:1481-1504`: existing
`taint_engine`, `set_register_taint` and `set_memory_taint` delegate through
`state()`/`state_mut()` and consequently emit `checkArchitecture` on an
unconfigured Context. Add the native taint guard for these related methods
while retaining every existing recording. Other taint inspection, generic
setters and propagation methods are absent from owner/scoped Context APIs.
Add their wrappers and matching scoped delegates together, including tainted
expression enumeration under the distinct symbolic guard. Existing public
callbacks remain the reentry boundary; active lifecycle mutation is separate.

The source-derived review justifies focused tests for unconfigured guard
priority, empty and wrapping accesses, aliases, pointer-only propagation,
live overlaps, unequal widths, the false-return union quirk, expression
membership versus flags, weak expiry and callback mutation/failure. ARM32,
Thumb and AArch64 callers should verify that these wrappers use execution's
actual owner state. Existing taint/core and Context execution corpora remain
integration regressions.
