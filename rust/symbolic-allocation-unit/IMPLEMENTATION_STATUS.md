# Callback-safe symbolic expression allocation

This is the approved ADR-067 implementation of the bounded ADR-066 plan.
Production changes are in `ferriton-arm-context-core` and the existing AST
foundation registry; the PyO3 crate is a differential verification adapter.

`SymbolicRegistry` now separates ID reservation from weak-owner publication.
The public generic volatile constructor performs extension auxiliaries first,
reserves the outer ID before symbolic simplification callbacks, then publishes
only after callbacks return successfully. A callback error leaves that ID
consumed while retaining successfully published nested expressions. The
instruction volatile constructor allows nested appends, then scans the live
ID range in ascending order and attaches every currently live expression,
including duplicate owners already attached by a nested call. Instruction
metadata is read after callbacks so callback changes are visible.

Existing callback-free creation remains available for implicit register,
memory, array, aligned and concretization paths. Registry seeding and those
implicit paths are outside this unit. No source-language binding was enabled.

The 325 recorded cases match exactly. All four generated shadow modes replay
325 cases with zero mismatches. The workspace passes format, locked offline
all-target check, Clippy with warnings denied, 666 tests and release build.
All 35 pre-existing adapters freshly match 44,106 recorded cases. The bridge
benchmark measured 182.17 us original versus 2.24 us Rust (81.25x) for this
serialized scenario fixture.

The source-aware rust-anything gate passes all 12 checks. Its size accounting
includes both the Python facade and the native C++ observer (267 Rust lines
versus 217 source lines, 1.2x); no gate check was waived. See
[validation](../symbolic-allocation-integration/validation.json) and the
[preservation audit](../symbolic-allocation-integration/AUDIT.md).
