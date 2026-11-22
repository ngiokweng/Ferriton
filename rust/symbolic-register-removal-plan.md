# Symbolic register expression removal

ADR-042 records the native contract for the register branch of Triton's
`SymbolicEngine::removeSymbolicExpression` on ARM32 and AArch64. This is the
bounded wave 3a unit following memory expression removal. The user approved
the proposed boundary and the register-removal implementation is complete;
this document retains its native planning evidence and scope decisions.

## Recorded native behavior

The pinned native observer covers 13 cases across ARM32 and AArch64. Each case
is run ten times, producing 36 observation rows per pass. The cases check a
live register expression, replacement of its register mapping, a changed
origin, a registered but unassigned volatile expression, repeated removal, an
AArch64 `w0` view of `x0`, and a live handle from a second engine with the same
numeric ID. Eight malformed requests return the adapter's stable invalid
request result. [Validation](symbolic-register-removal-planning/validation.json)
contains the source and binary fingerprints and exact observations. The
existing 23 recorded Rust adapters remain current at 31,063/31,063 cases.

Removal first checks whether the supplied expression ID is in the engine's
registry. If present and the expression is a register expression, it clears
the symbolic cell for the parent of the handle's current origin register, then
removes the ID. It does not compare the supplied handle's allocation identity
with the registry value. Therefore a stale handle can clear a newer register
mapping, changing the origin can clear a different parent while leaving the
original register attached to an unregistered expression, and a foreign
engine handle with a colliding ID can remove the local ID. Removing an
unassigned expression only drops its ID. The concrete register value does not
change, retained AST references stay live, and alias reads observe the
parent-cell clearing. These edge behaviors are part of the recording.

The adapter is one ready, bridgeable PyO3 export with no external dependencies.
The analyzer flags dynamic typing at the JSON request boundary and a low-risk
exception boundary. There are no direct tests for this observer. Native
coverage is based on the pinned C++ class; the two ARM CPU cores and shared
AST/registry implementation are already present in Ferriton.

## Approved implementation boundary

Register removal is implemented in `SymbolicRegistry` at
`ast-foundation-unit/src/port.rs`. It follows the memory-removal API's
ID-presence and expression-kind checks, clears the parent cell from the
expression's current origin register, then removes the ID. It does not change
the concrete CPU register value or invalidate retained ASTs. The adapter
dispatches volatile expressions to the existing volatile-removal API. Engine
copy/assignment, taint, callbacks and instruction execution remain separate.

Typed-core tests cover both ARM targets, replacement and stale handles, origin
mutation, AArch64 subregister aliases, volatile expressions, repeat removal,
and same-ID handles from another registry. A PyO3 adapter under
`rust/symbolic-register-removal-unit` records the frozen native cases and
verifies the new diff, retained adapter corpus, bridge benchmark, shadow modes,
affected gates and workspace checks. Validation is recorded in that unit's
`validation.json`.

## Source references and risks

Paths are relative to the pinned Triton checkout:

| Source | Relevant native rule |
| --- | --- |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:429` | ID membership, dispatch by expression type, origin-based concretization, then ID removal. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:101` | Register concretization clears the origin register's parent cell when valid. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:322` | Register lookup resolves aliases to the parent cell. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:75` | Engine assignment copies register expression table and ID registry state. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:1143` | Register assignment records the parent register as expression origin. |
| `src/libtriton/engines/symbolic/symbolicExpression.cpp:251` | Expression origin is mutable independently of the registry slot. |
| `src/libtriton/includes/triton/symbolicEngine.hpp` | Public removal API takes a shared expression handle. |

The principal risks are shared-handle identity versus numeric ID, mutable
origin, parent-register aliases, weak registry ownership, and preserving the
register's concrete value when its symbolic cell is removed. The exact native
error from a later lookup after removal is recorded as
`SymbolicEngine::getSymbolicExpression(): symbolic expression id not found`.
The source checkout and linked Triton binary are fingerprinted in the planning
validation. No dependency with unknown or absent Rust-crate fit is introduced
by the proposed production boundary.

## Checkpoint

The native planning checkpoint was completed under ADR-042. The user approved
the implementation boundary; ADR-043 and
`codex-symbolic-register-removal-2026-11-22` complete this Rust unit. See the
[implementation checkpoint](symbolic-register-removal-unit/README.md) and its
[validation](symbolic-register-removal-unit/validation.json).
