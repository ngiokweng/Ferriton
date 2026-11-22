# SymbolicEngine register contract research

Research is pinned to Triton
[`0ff0315021c416995e169334b25eb84f818caaeb`](../../Triton), principally
`src/libtriton/engines/symbolic/symbolicEngine.cpp` and its declared API in
`src/libtriton/includes/triton/symbolicEngine.hpp`. The source inventory and
native module fingerprints are in
[`symbolic-register-planning/validation.json`](../symbolic-register-planning/validation.json).

`SymbolicEngine` allocates `symbolicReg` to the architecture's register count
in its constructor (`symbolicEngine.cpp:38-44`). Lookup and concretization use
`Register::getParent()`: a child register therefore resolves the parent's
symbolic expression, while concretizing the child clears that shared cell
(`:101-107`, `:321-330`). `getSymbolicRegisters` copies non-null entries into
an unordered map (`:532-543`); only map membership is a portable assertion.

`symbolizeRegister` gets the parent metadata and reads the concrete value
before checking parent validity and mutability (`:632-642`). It next allocates
a register variable with the child register ID and width, inserts that child
into the parent's AST, seeds the variable with the captured concrete value,
creates a register expression and assigns it to the parent (`:643-658`). This
sequence means validation failures and alias writes must preserve ID and state
effects precisely.

`getRegisterAst` reads concrete state first. If a symbolic parent expression
exists, it returns an extraction of a reference to that expression; otherwise
it builds a bitvector from the concrete value (`:928-939`). It then applies
ARM-specific extension, shift, or vector-index properties (`:940-953`), which
the planning proposal leaves for the later operand/semantics boundary.

`insertSubRegisterInParent` has separate byte, word, larger-width and
zero-extension paths (`:1051-1112`). Some branches are x86-centric. The Rust
proposal limits this stage to ARM32/AArch64 metadata and records the AArch64
`wN`/`xN` and `vN`/`qN` parent relations, plus the supported ARM32 scalar
registers.

Register assignment rejects a non-parent register before comparing widths
(`:1143-1155`). Once validated, it changes expression type and origin before
testing mutability; only mutable registers update the table and synchronize
the evaluated concrete value (`:1157-1165`). `isRegisterSymbolized` asks the
stored expression root whether it contains symbolic variables (`:1251-1258`).

`Architecture::getConcreteRegisterValue` and
`Architecture::setConcreteRegisterValue` can dispatch registered callbacks
(`arch/architecture.cpp:319-354`). The captured register adapter has no
callbacks installed. Callback ordering and reentrancy therefore remain a
separate unit. Native observations also use the local build with AArch64 and
ARM32 backends; x86 aliases cannot be treated as supported by this evidence.

The recorded native scenarios and two unchanged original test methods agree
with these contracts. Full scenario definitions and exact outputs are in the
same planning directory.
