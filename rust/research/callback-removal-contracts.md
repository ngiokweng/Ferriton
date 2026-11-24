# Callback removal and idle clearing: primary-source contracts

This research prepares the next bounded unit after ADR-085. The native
source pin is `0ff0315021c416995e169334b25eb84f818caaeb` under
`rust/oracle-native/triton-pinned/`. C++ working-draft clauses were checked
on 2026-11-24. They explain the existing implementation; they do not add a
new callback contract.

## Identity, errors and state

`Context::removeCallback` directly forwards to `Callbacks::removeCallback`
without an architecture or engine check. Each typed overload selects its
one list and calls `removeSingleCallback`. That helper scans from the
beginning, erases the first equal entry and returns immediately. Equality
compares only `ComparableFunctor::ID_`, not closure contents or allocation
identity. Equal IDs are separate entries; repeated removal consumes their
earliest surviving entries one at a time. The existing Rust `CallbackId`
and first-position removal already express this rule.

Sources:
[context.hpp:321](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/context.hpp#L321),
[callbacks.cpp:102](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L102),
[comparableFunctor.hpp:67](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/comparableFunctor.hpp#L67).

An absent identity throws exactly `Unable to find callback for removal`.
An overload/kind mismatch throws `Incorrect callback kind for removal`.
Rust's existing typed `CallbackKind` dispatch always selects its matching
storage, so no signature-polymorphism selector is needed in a scoped
delegate. A missing removal leaves the lists and suppression unchanged.
After successful removal, `defined` becomes false only when the total
count across all five lists is zero. Removing the last entry of one kind
does not disable the other kinds.

Sources:
[callbacks.cpp:102](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L102),
[callbacks.cpp:113](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L113),
[callbacks.cpp:313](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L313),
[context.cpp:670](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/context/context.cpp#L670).

Removal itself does not recreate engines, modes, physical state, symbolic
IDs or suppression flags. A callback may remove a nonactive entry and then
throw or return a null symbolic node: the removal has already committed.
Concrete failure leaves its suppression flag set; symbolic failure has no
corresponding concrete suppression flag. A later missing-removal error
must not undo an earlier successful removal. These statements concern the
native removal operation, not arbitrary side effects in client destructors.

Source:
[callbacks.cpp:113-310](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L113).

## Valid erasure during traversal

All five native stores are `std::list`. Dispatch uses a range-for reference
to the current functor, without copying the list. List erasure invalidates
only iterators and references to erased elements. Thus erasing an earlier,
already completed callback or a later callback is valid, provided no other
active invocation is currently positioned at that entry. The earlier
entry does not run again, a removed later entry is skipped, and surviving
entries keep their order. Appending after removal still joins the live
traversal under ADR-085's existing insertion rule.

Sources:
[callbacks.hpp:100](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/callbacks.hpp#L100),
[callbacks.cpp:193](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L193),
[C++ list.modifiers paragraphs 2-5](https://eel.is/c++draft/list.modifiers),
[C++ stmt.ranged paragraph 1](https://eel.is/c++draft/stmt.ranged).

The contract concerns each registration entry, not merely its public ID.
If an active callback has the same ID as an earlier, inactive registration,
one removal may validly erase that earlier entry. A second removal can
reach the active entry and must be treated separately. Rejecting every
same-kind removal or every removal of an active callback's ID would reject
valid native programs.

During nested dispatch, every suspended outer iterator is still active.
A nested callback may erase a different entry in the outer list; it must
not invalidate an outer current iterator which will later be incremented.
Consequently, different-kind removal alone is not a sufficient safety
criterion. Guarded symbolic recursion can also have several active iterators
in the same list. These are language-rule consequences of the same loops,
not a claim that every nested case has already been measured.

Sources:
[callbacks.cpp:193-310](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L193),
[C++ stmt.ranged](https://eel.is/c++draft/stmt.ranged),
[C++ list.modifiers](https://eel.is/c++draft/list.modifiers).

Memory-read traversal has an additional callback boundary: after a memory
callback returns, native code may run `initLeaAst`, which can invoke
register-read callbacks, before clearing `mload` and incrementing the
memory-list iterator. The current memory registration therefore remains
an iterator anchor throughout LEA refresh, although its callable has
returned. A register callback can validly remove an earlier/later memory
registration there; removing that current memory registration and then
allowing refresh and traversal to return normally invalidates the pending
increment. Preserve callback -> refresh -> suppression reset -> next-entry
ordering when designing a Rust cursor.

Sources:
[callbacks.cpp:219](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L219),
[symbolicEngine.cpp:1262](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/engines/symbolic/symbolicEngine.cpp#L1262).

## Active erasure and clearing need a narrower claim

Erasing the current entry followed by an ordinary return reaches `++begin`
on its invalidated iterator. Clearing all callbacks during an invocation
does the same to at least that invocation's iterator, and potentially all
outer iterators. These ordinary-return paths are not valid native
equivalence witnesses. List erase also destroys the erased functor;
`ComparableFunctor` contains the `std::function` target by value, and the
target is destroyed with its wrapper. Retaining a whole snapshot of the
callback list would therefore change both visitation and owner lifetime.

Sources:
[callbacks.cpp:91](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L91),
[comparableFunctor.hpp:29](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/includes/triton/comparableFunctor.hpp#L29),
[C++ list.modifiers paragraph 5](https://eel.is/c++draft/list.modifiers),
[C++ func.wrap.func.con paragraph 31](https://eel.is/c++draft/func.wrap.func.con).

Do not extrapolate that iterator argument to every self-removal followed
by an exception. An exception escaping the callback bypasses the loop
increment. Whether a particular such program is valid then depends on the
remaining callable, capture and member-access lifetimes; target destruction
alone does not establish the same invalid-increment argument. No such
program should be run as a defined-behavior witness or described as proved
undefined by this research. Keep active-entry erasure, clear during
dispatch, destructor reentry and unusual exception/lifetime combinations
outside this bounded unit pending their own analysis and policy.

Sources:
[C++ stmt.ranged](https://eel.is/c++draft/stmt.ranged),
[C++ func.wrap.func.inv](https://eel.is/c++draft/func.wrap.func.inv),
[C++ func.wrap.func.con](https://eel.is/c++draft/func.wrap.func.con).

Idle `ArmContext::clear_callbacks` already corresponds to native
`Context::clearCallbacks`: empty the lists in memory-read, register-read,
memory-write, register-write, symbolic order and set `defined` false.
Neither native clear nor the existing Rust clear resets concrete
suppression. Clear after a dispatch has unwound from an error, then
register a new callback of the failed kind: that kind remains suppressed.
Clear is idempotent and needs no architecture. A new ordinary scoped clear
facade has no normally returning in-callback equivalence domain, because
some callback entry necessarily supplies that scoped view. Recommend
leaving scoped clear separate, and measuring owning clear only with no
live traversal, including post-exception clear/re-registration.

Sources:
[callbacks.cpp:17](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L17),
[callbacks.cpp:91](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/callbacks/callbacks.cpp#L91),
[context.cpp:665](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/context/context.cpp#L665),
Rust baseline `arm-context-core/src/lib.rs:360`, `:372`.

## Minimal proposed Rust design

Add a documented scoped `remove_callback(kind, id)` delegate to the
existing owning method. Keep `Vec<(CallbackId, Rc<F>)>` and first-ID
removal. Each registration creates a distinct Rc allocation even when
public IDs are equal. The invocation's existing cloned current Rc is a
stable identity anchor across vector shifts and reallocations; compare
using `Rc::ptr_eq`, never the public ID.

After the callback succeeds, find that same Rc in the current live list
and advance from its current position. For memory reads, do this after
LEA refresh succeeds. Retain a fast path when the current slot still holds
the same Rc; only search when earlier erasure shifted it. This preserves
the current append-only linear walk rather than introducing a full scan
after every callback. No snapshot, replacement storage, unsafe code,
additional production dependency or automatic suppression reset is needed.
Rust's `Rc::ptr_eq` is documented in
[std::rc::Rc](https://doc.rust-lang.org/std/rc/struct.Rc.html#method.ptr_eq).

For defined native removals, the anchor survives, including when a nested
invocation changes an outer list. If it is absent, native ordinary-return
behavior is outside the accepted domain. Rust still must remain memory
safe and avoid panic; specify a conservative extension such as ending that
affected traversal, but do not claim its result matches native behavior.
The concrete policy belongs in the proposed unit's approval, not in a
silent new error or a blanket rejection of valid mutations.

Recommended witnesses before implementation: both ARM targets and
unconfigured symbolic dispatch; all five kinds; erasing preceding and
following entries; duplicate-ID first removal; same-kind remove then
append; missing removal caught inside the callback versus propagated;
committed throw/null removals and retry; nested removal of a nonactive
entry in an ancestor list; actual memory-read/LEA refresh removals;
retained node/AST/state observations; idle clear and post-failure
clear/re-registration. Erased noncurrent closure owners must not be kept
alive merely to simplify the Rust traversal. Finite traces support only
the scenarios actually frozen, not full destructor, graph-owner or public
API equivalence.
