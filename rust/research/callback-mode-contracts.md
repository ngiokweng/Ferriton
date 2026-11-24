# Context and callback-scoped mode controls: primary-source contracts

Proposed bounded next unit after ADR-081: add owning
`ArmContext::clear_modes`, plus scoped `CallbackContext::set_mode` and
`CallbackContext::clear_modes`. Reuse the existing owning `set_mode`.
The native references are `Context::setMode` and `Context::clearModes`,
including their use from a callback's Context argument. Source pin:
`0ff0315021c416995e169334b25eb84f818caaeb` under
`rust/oracle-native/triton-pinned/`.

## One shared mode set and no architecture guard

`Context::setMode` immediately delegates to `Modes::setMode`. It checks
neither architecture nor symbolic engine. Setting true inserts the enum;
setting false erases it. Repeating either is idempotent. No callbacks,
engine reconstruction, physical writes, expression allocation or rollback
are performed by the setter. `isModeEnabled` reads the same set.
`Context::clearModes` directly delegates to `Modes::clearModes`, which
empties that same set. It does not reconstruct Modes or restore the
PC_TRACKING_SYMBOLIC constructor default. Repeated clears are idempotent
and also require no architecture or symbolic engine.
Sources: [context.cpp:695-706](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/context/context.cpp#L695),
[modes.cpp:40-56](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/modes/modes.cpp#L40).

Context creates a shared Modes object and passes it to its AST context,
symbolic engine, taint engine and IR builder. Retaining an AST context
handle therefore does not freeze modes. Existing nodes retain their graph;
new factory calls consult current mode flags. The native default enables
only PC_TRACKING_SYMBOLIC, and the twelve declared IDs are 0..11.
Sources: [context.cpp:173-178,539-559](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/context/context.cpp#L173),
[astContext.cpp:23-25](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/ast/astContext.cpp#L23),
[symbolicEngine.cpp:23-30](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/engines/symbolic/symbolicEngine.cpp#L23),
[modes.cpp:16-18](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/modes/modes.cpp#L16),
[modesEnums.hpp:32-45](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/modesEnums.hpp#L32).

Current Rust already shares the same `Rc<RefCell<Modes>>` among the owning
Context, AST context and registry. Scoped `is_mode_enabled` and
`ast_context` exist, but scoped `set_mode` and both Context `clear_modes`
facades are absent. A caller can currently
reach shared mode mutation indirectly through the returned AST context;
the proposed controls are direct Context facades over existing semantics,
not a new mode engine.
Rust source: `arm-context-core/src/lib.rs:90-96,105-114,172-177,1303-1313`;
`ast-foundation-unit/src/port.rs:6011-6012`.

## Callback ordering and failure prefixes

Every callback receives the owning Context reference. An earlier callback's
mode edits are visible to later callbacks and nested operations immediately.
Native dispatch has no exception rollback. A thrown concrete callback
leaves its corresponding suppression flag true because the reset lies
after the callback invocation. A retry of that concrete kind skips its
callbacks; another concrete kind still runs. Mode mutation must neither
clear nor replace these flags. Symbolic callbacks have no such suppression
and may reenter with a fixture recursion guard. If a symbolic callback
returns null, mode changes preceding the rejection still persist.
Sources: [callbacks.cpp:17-23,193-204,211-297](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L193).

Use short mode borrows: release every `RefCell` borrow before invoking a
nested Context operation. Preserve existing explicit borrow-error boundaries;
do not add native-equivalence claims for caller-held conflicting Rust guards.

## Immediate AST witness and optional storage probes

The planning observer retains `getAstContext()` before entering callbacks
and constructs `bvor(bv(7,8), bv(0,8))` using that retained context after
mode changes. With both AST_OPTIMIZATIONS and CONSTANT_FOLDING disabled,
the result is BVOR. AST_OPTIMIZATIONS enabled returns the first operand
directly; otherwise CONSTANT_FOLDING enabled creates a BV literal. Kind,
value, width and first-operand identity distinguish these paths. A BVOR
handle created before the controls remains a BVOR after them. These
probes allocate no symbolic expressions or variables. Clearing all modes
restores the unoptimized BVOR path, including when the constructor's
PC_TRACKING_SYMBOLIC flag had originally been present.
Source: [astContext.cpp:337-374](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/ast/astContext.cpp#L337).

For MEMORY_ARRAY and ALIGNED_MEMORY, the controls only edit flags; they must
not implicitly clear, translate, merge or recreate existing storage. Dynamic
engine checks read shared modes. A public `getMemoryAst` first reads
concrete memory (therefore runs GET callbacks), then consults the current
flags: an array read uses SELECT and may lazily allocate ARRAY; an aligned
non-array read can return an existing cached AST directly. A GET callback
toggle consequently affects the same outer read's subsequent branch.
Sources: [symbolicEngine.cpp:383-391,859-914,1344-1351](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/engines/symbolic/symbolicEngine.cpp#L859).

Observe storage through established public/cache-aware seams and sorted
membership snapshots; do not call protected `getAlignedMemory` from a new
observer, and do not retain a cloned registry across callbacks. Keep mode
mutation-only rows separate from reads that themselves allocate arrays or
change registry membership. Any ARRAY or cache probes must use existing
already-portable operations, and their extra allocations must be modeled
as probe effects. ARRAY and aligned-cache probes are optional future
coverage and are not measured by this planning observer. Full cross-mode
memory consistency is outside this unit.

## Proposed finite native matrix and implementation proof

The bounded planning observer covers declared mode flag changes and clears,
both ARM targets, and five callback kinds: memory/register GET/SET and
symbolic. An ordered two-callback chain observes changes immediately;
failure followed by retry checks committed mode edits and concrete-kind
suppression. Direct controls and unconfigured direct/symbolic entry
observe the absence of architecture guards. Seeded r0 and memory owners
provide ID, physical-state and taint preservation witnesses. Record all
twelve flags, row order, callback visits, exact errors, physical values
and selected seeded symbolic owner IDs where configured. Check that the controls
themselves do not allocate IDs or alter owners/taint/physical state.

Nested same-kind/other-kind dispatch and symbolic null-return paths are
source-derived follow-up test candidates, not newly measured coverage in
this observer. Do not infer such coverage from the two-callback chain or
from an ordinary thrown-error retry.

Use a separate independently derived finite model for pure flag/dispatch
rows; mark complete AST/state snapshots outside that model as native
regression evidence. Repeated native runs establish fixture determinism,
not complete application equivalence. The retained-context BVOR witness
measures immediate AST mode effects. Optional array and aligned witnesses
must be separately recorded before making new storage-consumer claims;
they must not silently expand into engine lifecycle mutation.

After plan approval, add `ArmContext::clear_modes(&mut self)` delegating to
the existing shared Modes operation. Add `CallbackContext::set_mode(&mut
self, mode: Mode, enabled: bool)` and `CallbackContext::clear_modes(&mut
self)` delegating to their owner, with concise docstrings.
No new dependency, public enum or production storage algorithm is needed.
Add binding-free tests and a verification adapter; record native behavior
before implementation, then require exact build/diff, bridge-inclusive
benchmark, four shadow modes, source-aware gate and retained replays.
All previous bytes and source pins remain preserved. Do not claim a new
Rust diff/gate or speed measurement at the native planning checkpoint.

## Explicit exclusions

This unit does not add callback-list mutation, reset,
architecture replacement, concrete-state replacement, new mode consumers,
ARM execution/IR, solver or LLVM. Invalid forged native mode discriminants,
native allocation failure, ID wraparound, cyclic graphs and unbounded
callback recursion retain prior exclusions. The concrete-state callback
owner issue is documented separately in
[concrete-state-contracts.md](concrete-state-contracts.md).
