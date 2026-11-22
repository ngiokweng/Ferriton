# Native SymbolicEngine registry port plan

ADR-032 records the native characterization for the first SymbolicEngine unit
in wave 3a. The user approved the plan and ADR-033 records the completed
implementation. The oracle is Triton at
`0ff0315021c416995e169334b25eb84f818caaeb`. The unit covers allocation and weak
registries for variables and expressions, the corresponding lookups and
snapshots, expression slicing and symbolization, concrete values for
undefined-kind variables, and registry copy and assignment with the existing
PathManager. The [native checkpoint](symbolic-registry-planning/README.md)
records the evidence and how to reproduce it. The Rust results are in the
[implementation checkpoint](symbolic-registry-integration/README.md).

## Native contract

| Operation | Required behavior |
| --- | --- |
| Variable creation | Use an independent, zero-based variable ID counter. Advance it before construction and retain the advance on width errors. The valid width range is 1–512. Preserve the variable kind, full u64 origin, canonical `SymVar_<id>` name, and mutable alias. |
| Variable lookup | By ID, distinguish missing from expired entries. Looking up an expired ID repeatedly leaves the same error. Lookup by name checks the current canonical name and alias of live entries in one pass and skips expired entries. Only an all-variables snapshot sweeps expired entries. Return that snapshot in ascending ID order. |
| Expression creation | Advance a separate expression counter before callback-free simplification. A null root with `AST_OPTIMIZATIONS` disabled consumes an ID. With optimizations enabled, for a root SX/ZX whose value child is neither a reference nor a variable, allocate a volatile inner expression first and replace the existing child with a reference to it. Repeat for nested extensions in inside-out allocation order and prefix each inner comment with `Extended part - `. Reuse the original root node. |
| Expression lookup | Existence checks test liveness without mutation. The first ID lookup of an expired entry reports expiry and erases it. Later lookups report missing. All-expressions and tainted-expressions queries also sweep expired entries. The tainted query reads the stored flag. |
| Volatile removal | Erase the receiving engine's entry by the supplied handle's numeric ID. Removing a missing ID is a no-op. A foreign volatile handle with a colliding ID removes the local entry without destroying either expression. |
| Slicing | Reject a null expression and propagate the missing-root error. Include the seed and traverse its transitive reference DAG independently of registry membership. Preserve native traversal order for overwrites of duplicate expression IDs. Returned maps hold strong handles to the selected expressions. |
| Concrete values | For undefined-kind variables, check the width limit before attempting an update, then resolve storage by the canonical name in the shared `AstContext`. Preserve the distinction between a missing node, its expired entry, and a live node. Width overflow preserves the previous value. |
| Symbolization | Look up the expression first, allocate an undefined-kind variable, create or reuse its context node, copy the old root's evaluation into that variable, and replace the existing expression's root. Preserve partial effects on failure, including consumed IDs and expired entries. Reuse the shared graph's root replacement behavior so references keep the same expression handle. |
| Copy and assignment | Copy both counters, weak tables, and the PathManager's path list into independent containers. The copies share live entry identity, modes, and the AST context. Assignment replaces the destination's registry state and owners. Self-assignment preserves state. Registry cleanup in one copy leaves the other copy's entries alone. |

The registries and their copies hold weak references. A variable AST node owns
its variable and a reference AST node owns its expression. Successful lookups
and returned snapshots own the handles they return. Releasing those owners can
expose an expired registry entry even while both engine copies live. Two engine
copies can allocate distinct variables with the same numeric ID and canonical
name. Within their shared context, an equal-width collision reuses the existing
AST node and its concrete value. A different width fails. An expired context
entry remains a tombstone as specified by the graph foundation.

The source of these rules is
`engines/symbolic/symbolicEngine.cpp` in `Triton/src/libtriton`, especially
lines 23–93, 236–288, 369–526, 559–574, 663–674, 1219–1227, and 1311–1338.
See also `engines/symbolic/symbolicSimplification.cpp:183`,
`engines/symbolic/symbolicExpression.cpp:63` and `:202`,
`ast/astContext.cpp:1018` and `:1075`, and `ast/ast.cpp:3648`.

## Ordering and supported domain

Under the approved contract, an ambiguous canonical-name or alias lookup may
return any eligible live entry. Expression snapshot maps and tainted
expressions promise membership and handle identity. The JSON observer sorts
their IDs for comparison and separately records raw iteration and candidate
selection on the pinned build. It does not use the raw order or winning
collision ID as a cross-platform expectation. IDs retain ascending order in
the variable snapshot, as required by the original's `std::map`.

Use the pinned callback-free Windows ARM32/AArch64 oracle on a 64-bit host.
Supported inputs include the declared variable and expression kinds, valid AST
DAGs, width and value failures, live and expired handles, Unicode and embedded
NUL text. A null root with AST optimizations enabled dereferences a null pointer
in the original. The observer accepts up to 256 nested SX/ZX nodes when it
checks inputs to the expression factory with AST optimizations enabled.
Register/memory expression removal, synchronization to registers and byte
memory, aligned and array memory, effective addresses, instruction-driven
expression creation, callback dispatch, taint propagation, solvers and LLVM
are separate units. Reading the tainted flag of a registered expression belongs
to this unit.

## Implementation and verification order

1. Bridge `symbolic_registry.py` into `rust/symbolic-registry-unit` and record
   with the preserved native inputs before changing production Rust.
2. Put the typed registry and verification operations on the shared
   `ast-foundation-unit/src/port.rs` graph. Reuse `SymbolicVariable`,
   `ExpressionHandle`, `AstContext`, `Modes`, `PathManager`, and the iterative
   graph traversal. Use the existing `Rc`/`Weak` ownership model, standard
   maps and numeric types already in the workspace. Copy the path list and
   weak maps while sharing their backing objects. Keep the Python facade thin
   and verify the typed API through the binding-free `ast-foundation-core`.
3. Run the generated bridge build, exact diff, benchmark, shadow modes and
   gate. Add typed checks for cleanup, ownership, context sharing and
   iteration-independent membership. Rebuild the shared-source facades and
   replay retained recordings. Run the locked workspace checks and update the
   measured adapter map at the implementation checkpoint.

The reference analysis covers 18 ready adapters in one package, with no
blocked or `keep` units. The reported `start_here` adapters already have Rust
ports. At planning time the measured map identified `symbolic_registry.py` as
the remaining adapter. Its `_symbolic_registry_oracle` dependency has unknown crate fit
because it is the native test helper. The production model uses the shared
Rust graph and its existing dependencies. See
[analysis](symbolic-registry-planning/analysis.json) and
[port map](PORT_MAP.md).
