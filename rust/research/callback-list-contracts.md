# Callback-scoped registration: primary-source contracts

Proposed bounded unit after ADR-083: expose the existing six registration
flavors on `CallbackContext`, and make the three dispatch loops observe
callbacks appended while their list is being traversed. The native API has
five typed callback kinds; Rust's immutable and mutable memory-read helpers
share the same native memory-read kind. No new production dependency,
callback-removal facade, list clearing or Context lifecycle operation is
needed for this unit.

Native source pin: `0ff0315021c416995e169334b25eb84f818caaeb` under
`rust/oracle-native/triton-pinned/`. Source links below refer to that pin.
The language-rule links are the C++ working draft, consulted 2026-11-24;
they explain the native list/range-for behavior rather than proposing a
different callback contract.

## Registration appends immediately

`Context::addCallback` forwards directly to `Callbacks::addCallback`, with
no architecture or symbolic-engine guard. Each matching overload performs
`push_back(cb)` on its corresponding list, then sets the global `defined`
flag true. All five stores are `std::list`, not `std::vector`. A mismatched
native kind/signature returns without adding; the proposed Rust methods
are typed by kind already and need no polymorphism selector.
Sources: [context.hpp:316](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/context.hpp#L316),
[callbacks.cpp:26](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L26),
[callbacks.hpp:100](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/callbacks.hpp#L100).

Registration neither deduplicates nor replaces an existing callback. Equal
identities append distinct entries, and each is called in insertion order.
`ComparableFunctor` copies a `std::function` plus caller identity; equality
compares only the identity pointer. The existing Rust `CallbackId` is the
caller-selected counterpart, not an automatically unique registration
token. Reuse the existing owning registration methods and their lifetime
requirements; do not infer replacement semantics from equal IDs.
Sources: [callbacks.cpp:26](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L26),
[comparableFunctor.hpp:29](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/comparableFunctor.hpp#L29),
[comparableFunctor.hpp:67](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/comparableFunctor.hpp#L67).
Rust baseline: `arm-context-core/src/lib.rs:33`, `:205`, `:215`, `:225`,
`:233`, `:242`, `:250`.

## Same-kind appends join the current traversal

Native dispatch uses range-for over the live list. List insertion preserves
iterators and references, including the existing end iterator. Range-for
increments the current iterator after the callback returns, then compares
it against that end. Therefore a callback appended to the active list is
visited later in the same dispatch, after entries that were already ahead
of it. A snapshot of the original list, or a fixed initial length, omits
valid observable calls. The same rule applies to symbolic simplification
and all four concrete callback kinds.
Sources: [callbacks.cpp:193](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L193),
[callbacks.cpp:219](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L219),
[callbacks.cpp:245](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L245),
[callbacks.cpp:268](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L268),
[callbacks.cpp:291](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L291),
[C++ list.modifiers](https://eel.is/c++draft/list.modifiers),
[C++ stmt.ranged](https://eel.is/c++draft/stmt.ranged).

The current Rust loops capture `Vec::len()` once at lines 347, 394 and 477.
With append-only scoped mutation, a monotonically increasing index checked
against the live length preserves native visitation order. Clone only the
currently selected `Rc` before calling it, releasing all list borrows so
an append can reallocate the vector safely. Keep each appended closure
owned by the existing list; do not clone the entire callback list. Update
the old comment at line 396, which currently relies on scoped mutation
being unavailable. The existing immutable and mutable memory-read flavors
must continue using one ordered list and the same suppression flag.
Rust baseline: `arm-context-core/src/lib.rs:47`, `:53`, `:205`, `:215`,
`:333`, `:374`, `:470`, `:1280`.

No native bound limits an append chain. A callback that always appends
another callback which does the same can make traversal unbounded. A
production cap would change native semantics; bounded fixtures should
use explicit one-shot/finite-depth guards. Symbolic reentry likewise
requires a client guard because the native symbolic chain has no concrete
recursion-suppression flag. This is a caller termination condition, not
permission to add a new error or silently truncate the callback chain.
Source: the unbounded loops at
[callbacks.cpp:193](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L193)
and [callbacks.cpp:211](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L211).

## Nested dispatch and committed errors

A cross-kind append takes effect immediately. A nested dispatch of that
other kind sees the updated list. If that other kind also has an active
outer traversal, the appended entry can run again when that outer traversal
later reaches it under normal list semantics.
Concrete reentry of the currently active kind is suppressed by that kind's
flag; registration itself neither consults nor resets suppression. Other
concrete kinds have independent flags. Symbolic callbacks have no such
flag and feed each returned node into the next callback.
Sources: [callbacks.cpp:17](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L17),
[callbacks.cpp:193](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L193),
[callbacks.cpp:211](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L211).

If a callback appends and then throws, the append remains in the owner;
there is no rollback. The current traversal stops before later entries.
For concrete kinds the flag remains true because its clearing statement is
after invocation, so a later same-kind retry skips callbacks, including
the newly appended ones. For symbolic callbacks a later retry runs the
retained chain again. Null symbolic returns stop with the existing exact
error after any prior append has committed. Record this separately from
a thrown callback; null is not a Rust panic.
Sources: [callbacks.cpp:193](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L193),
[callbacks.cpp:219](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L219),
[callbacks.cpp:245](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L245).

Memory-read invocation has an additional ordering edge: native refreshes
the mutable operand's LEA after every successful callback, before clearing
memory-read suppression and advancing to the next callback. Appended
memory-read entries must observe the same live operand and per-callback
LEA updates. If LEA refresh throws, append state remains and suppression
stays set. Preserve Rust's separate `dispatch_memory_read` path rather
than collapsing it into a generic callback loop.
Source: [callbacks.cpp:219](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L219).
Rust baseline: `arm-context-core/src/lib.rs:470`.

## Why removal, clear and lifecycle remain separate

Native removal erases the first identity match or throws
`Unable to find callback for removal`. Removing an entry other than the
one currently traversed preserves the active list iterator; erasing the
currently executing entry invalidates that iterator. `clearCallbacks`
erases every list entry, which also invalidates an active iterator and
destroys its live functor. Native range-for subsequently increments that
iterator, so ordinary returning self-removal/clear is not a defined
equivalence target. Removing an entry participating in an outer nested
dispatch has the same problem even if its kind is different from the
innermost kind. Cross-kind mutation alone is therefore insufficient as
a general safety rule; every active traversal matters.
Sources: [callbacks.cpp:91](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L91),
[callbacks.cpp:101](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L101),
[C++ list.modifiers](https://eel.is/c++draft/list.modifiers),
[C++ stmt.ranged](https://eel.is/c++draft/stmt.ranged).

These facts justify choosing registration-only scope; they do not justify
describing all active-list mutation as undefined. Same-kind append and
erasure of a nonactive entry are defined operations. A later removal plan
must identify its supported lifetime/iterator contract without inventing a
new error for valid native cases. Context reset also reconstructs engines,
clears architecture, callbacks and modes, and stays outside this unit.
Source: [context.cpp:591](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/context/context.cpp#L591).

## Required bounded native witnesses before implementation

Freeze exact traces for all five kinds, both ARM targets and unconfigured
symbolic dispatch: same-kind append before an existing tail; duplicate
identities; append-once chains of multiple depths; cross-kind append before
nested dispatch; same-kind concrete nested suppression; guarded symbolic
reentry; append then throw and retry; append then symbolic null return and
retry. Trace rows must distinguish initial, appended and nested callbacks,
returned symbolic-node identity/value and committed state after errors.
When mutable memory-read or LEA behavior is claimed, add native witnesses
that actually edit and refresh the live operand. Do not infer this from
an immutable-read-only matrix.

Preserve caller-held Rust borrow-conflict exclusions and prior native
allocation/ID-wraparound/private-state/cyclic-graph exclusions. Finite
traces establish the measured registration scenarios, not ARM execution,
whole-application equivalence or a new callback-removal contract.
