# SymbolicEngine register state: one-unit proposal

This is the bounded Rust unit following ADR-033. It defines register state and
register-facing AST operations for the supported ARM32/AArch64 architectures.
The user approved this boundary and first unit on 2026-11-22; the implementation
checkpoint is [here](symbolic-register-unit/README.md). Native behavior and
fixture coverage remain recorded in the [planning checkpoint](symbolic-register-planning/README.md).

## Approved boundary

Implement the native register-expression table as part of the shared AST core,
using existing `Register`, `SymbolicVariable`, `SymbolicExpression`, and
`AstContext` types. The per-register table is indexed by architecture register
ID and owns expression handles; aliases resolve through the parent register.
Extend `ferriton-architecture-values-core::RegisterSource` with a separate
`RegisterState` trait for callback-free concrete reads and writes, implemented
by the existing ARM32 and AArch64 CPU targets. Register operations take the
register ID and that interface as an argument; the AST core keeps no borrowed
CPU object. The bridge can then verify concrete state shared with the symbolic
engine. Implement these bounded operations:

- Query and snapshot the symbolic register table; test whether a register's
  expression contains a symbolic variable.
- Concretize one parent or all registers, and construct a register AST from
  the parent's expression or the supplied concrete value, projecting its
  native high/low range.
- Symbolize a mutable register, preserving the original variable and
  expression IDs, variable origin, concrete initialization, parent insertion,
  and failure ordering.
- Assign an expression to a parent register, preserving validation order,
  expression metadata updates, immutable-register behavior, and the concrete
  value returned for synchronization by the caller.
- Support AArch64 scalar aliases (`wN`/`xN`, `wsp`/`sp`), vector aliases
  (`vN`/`qN`), and the ARM32 registers in the native corpus.

The port belongs in `ast-foundation-unit/src/port.rs`; the plain
`ast-foundation-core` target is the implementation surface. The CPU targets
implement the register-state interface by forwarding through their existing
register and read/write APIs. Keep the PyO3 observer as a test adapter only.
Add a binding-free consumer that shares concrete state between the CPU target
and AST core, and add focused Rust tests for parent projection, alias lookup,
synchronization values, and rejected assignments. Preserve the existing
registry constructor and AST behavior.

The evidence covers core, unshifted register operands with no callbacks
registered. It does not establish callback dispatch, shifted/extended/vector
lane operand transformations, x86-only byte aliases, instruction execution,
taint, or symbolic memory. Expression removal beyond the already implemented
volatile-expression operation remains separate. These boundaries prevent a
register-state unit from claiming broader engine behavior.

## Pinned source contract and reviewed risks

The oracle is Triton commit `0ff0315021c416995e169334b25eb84f818caaeb`.
Read the following source before implementation:

| Behavior | Source and risk |
| --- | --- |
| Register concretization clears the parent cell only when the parent ID is valid; clearing all retains the architecture-sized table | `src/libtriton/engines/symbolic/symbolicEngine.cpp:101-115` |
| Register lookup maps every subregister to its parent and preserves the exact invalid-register error | `src/libtriton/engines/symbolic/symbolicEngine.cpp:321-330` |
| Register snapshots include live cells; public map iteration is not a stable ordering contract | `src/libtriton/engines/symbolic/symbolicEngine.cpp:532-543` |
| Symbolization reads parent metadata and concrete state before validating parent/mutability; only then allocates a variable, inserts the subregister, seeds its value, creates an expression and assigns it | `src/libtriton/engines/symbolic/symbolicEngine.cpp:632-659` |
| Register AST reads concrete state, then either slices a reference to the parent expression or builds a concrete bitvector; ARM operand decorators follow afterward and are outside this proposal | `src/libtriton/engines/symbolic/symbolicEngine.cpp:928-955` |
| Subregister insertion differs by register width and mutates graph shape; ARM-target and unsupported width cases must stay explicit | `src/libtriton/engines/symbolic/symbolicEngine.cpp:1051-1112` |
| Assignment checks parent identity before width; it changes expression type/origin before the mutable check and writes the evaluated concrete value only for mutable parents | `src/libtriton/engines/symbolic/symbolicEngine.cpp:1143-1165` |
| Symbolized state comes from the expression root, not just the register map entry | `src/libtriton/engines/symbolic/symbolicEngine.cpp:1251-1258` |
| Architecture reads/writes may dispatch callbacks in the full engine; callback behavior is not characterized here | `src/libtriton/arch/architecture.cpp:319-354` |

Register snapshots are compared by membership, not unordered-map iteration
order. The native test fixture includes the pinned ARM backends; x86 is not
available in that build and is outside the project's accepted architecture
scope. The original's `symbolizeRegister` calls can trigger architecture
callbacks; this proposal's equivalence boundary has no callbacks registered.

## Dependencies and implementation checkpoint

Production types already exist in the shared AST core and
`ferriton-architecture-values-core`; no new runtime dependency is proposed.
The analyzer identifies the test-only `-symbolic-register-oracle` helper as
unknown fit, not as a production Rust dependency. The implementation bridges
and records `symbolic_register.py`, ports the shared core and CPU seams, and
checks the binding-free consumer. The [checkpoint](symbolic-register-unit/README.md)
records build, exact diff, benchmark, shadow and gate results. Stop at that
implementation checkpoint before selecting another unit.

Approval recorded: the register-state boundary above and this first unit.
