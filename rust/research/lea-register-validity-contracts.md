# LEA base/index register-validity contracts

Research for proposed ADR-096 planning after completed ADR-095. Native
citations are relative to `rust/oracle-native/triton-pinned/`, at commit
`0ff0315021c416995e169334b25eb84f818caaeb`. These are source-derived
contracts; this document alone establishes no recording, Rust equivalence,
gate result or performance claim.

## The bounded gap

Native `src/libtriton/engines/symbolic/symbolicEngine.cpp:1262-1309`
checks **current-CPU register validity** when selecting the working width
and deciding whether to read base/index. The current shared Rust builder,
`rust/ast-foundation-unit/src/port.rs:1852-1925`, instead treats any
non-`INVALID` base/index ID as valid. Consequently a real register copied
from the other ARM target can select a wrong working width and trigger an
observable callback or invalid-register error where native substitutes zero.

The native validity predicate uses only the stored ID:
`src/libtriton/arch/architecture.cpp:113-121`. The current CPU determines
its valid registers, including flags, through
`src/libtriton/arch/arm/arm32/arm32Cpu.cpp:140-161` and
`src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:233-250`. A valid ID is not a
promise about arbitrary mutated parent/range/operand metadata.

Use real immutable register metadata from two separately configured
contexts for foreign-register probes. Do not manufacture enum casts or
mutate bit ranges. Native skips a foreign field before any concrete read;
calling its concrete read directly is a different API and can dispatch a
callback before throwing (`arm32Cpu.cpp:635-664`,
`aarch64Cpu.cpp:646-653,926`).

## Width and arithmetic

`symbolicEngine.cpp:1269-1289` establishes this sequence:

1. Working width comes from a CPU-valid base, otherwise a CPU-valid index,
   otherwise the displacement's nonzero bit width, otherwise GPR width.
2. A nonzero PC-relative value replaces the base expression, but **does not
   replace the width rule**. A valid base still supplies width without being
   read. A foreign base supplies neither width nor a read.
3. Without PC-relative input, an invalid base contributes a zero node at
   working width. An invalid index contributes the same kind of zero node,
   then follows the existing multiplication by scale.
4. Index subtraction is selected from the index operand's property even
   when that index is invalid. Preserve the AST operation rather than
   simplifying subtraction of zero in handwritten glue.
5. Displacement, scale and every arithmetic node retain the existing
   factories. Valid base/index widths can still disagree and raise normal
   factory errors: multiplication checks equal widths at
   `src/libtriton/ast/ast.cpp:738-743`; addition does so at `:487-495`.

A default `Immediate` is **one bit wide**, not zero bits: its constructor
only initializes value (`src/libtriton/arch/immediate.cpp:32-34`) and the
base `BitsVector` starts with high=low=0
(`src/libtriton/arch/bitsVector.cpp:17-19,45-47`). A default memory operand
with both absent or foreign registers therefore uses one-bit displacement
width. The GPR fallback exists in source but is outside a canonical-metadata
fixture unless a safe zero-width displacement is demonstrated. Do not use
an exception that partially mutates `BitsVector` as an oracle shortcut:
`bitsVector.cpp:73-83` writes its range before validating it.

The already implemented valid-segment stage remains after this arithmetic
(`symbolicEngine.cpp:1293-1299`). Any narrower-segment unsigned SX wrap,
segment read order and resulting AST structure retain ADR-095's contract.
A changed working width can change that SX count; test selected valid
segments with skipped foreign base/index rather than assuming independence.

## Reads, decorations, errors and publication

Base, index and segment construction are separate statements. Their
observable register-read stages follow that order, omitting skipped fields
and the PC-replaced base. Repeated use of the same register still reads at
each applicable stage. `getRegisterAst` performs the concrete read first,
then selects current symbolic ownership and applies extend/shift/vector
decoration (`symbolicEngine.cpp:928-956`). Foreign metadata must skip this
entire reader and its decorations. Width selection uses the register's
stored bit size, before decoration; a valid width-changing extension can
therefore preserve a later factory error. No new decoration algorithm is
part of this leaf (`symbolicEngine.cpp:803-832`).

Publication occurs only after all reads and factories succeed
(`symbolicEngine.cpp:1302-1307`). A failed callback or decorated-width error
retains the old LEA and numeric address; earlier mutations remain committed.
Successful engine `force=false` still publishes the LEA but preserves a
nonzero address. Context ignores its force argument and calls the default
engine overload (`src/libtriton/context/context.cpp:1057-1060`;
`src/libtriton/includes/triton/symbolicEngine.hpp:305`). Widths below eight
skip the builder entirely; an unconfigured Context checks its symbolic
engine first. Zero numeric address is not a no-op: it is updated after
successful construction even with engine `force=false`.

Register suppression clears only after successful callback completion
(`src/libtriton/callbacks/callbacks.cpp:246-263`). Memory-read callbacks
refresh an existing LEA after each successful callback, before clearing
memory suppression (`:218-238`). A failing valid-register read can leave
both kinds suppressed; retry must retain that behavior. Skipping a foreign
field must not create or clear suppression as a side effect.

## Proposed integration and tests

The two existing entry paths determine metadata validity without reading:
plain registry at `rust/ast-foundation-unit/src/port.rs:1834-1845`, owning
Context at `rust/arm-context-core/src/lib.rs:858-875`. They already compute
segment validity through `cpu.get_register(id).is_ok()`. Supply analogous
base/index validity to the shared reader builder, then use those flags for
width selection and read decisions. A small validity aggregate is an
option if separate booleans make the public helper's argument list unclear.
Document its current-CPU contract and adapt both callers. Scoped Context
already delegates at `arm-context-core/src/lib.rs:1675-1676`.

Recommended finite matrix: both targets; absent/current/foreign base and
index; foreign base with current index of a different width; current base
with foreign index; both foreign with explicit and default displacement;
PC-relative zero/nonzero; positive/wrapping values, scale zero/nonzero and
index subtraction; selected valid/foreign segment controls; zero/nonzero
stored addresses and engine/Context force overloads. Observe actual nodes,
width, value, symbolization, SMT/hash/depth, old-node identity and ordered
callbacks. Include one-to-seven-bit memory no-ops, valid width-mismatch
errors, committed valid-register callback mutation and sticky retry, plus
one/two memory callback refreshes. A callback that throws on any unexpected
foreign read makes accidental dispatch directly observable. Binding-free
tests should cover registry, owning and scoped APIs after approval.

No new dependency, donor-CPU routing or active-lifecycle design blocks
this leaf: it uses existing metadata lookup, reader and AST factories.
No production change is authorized by this research. Arbitrarily mutated
metadata, full mode/decoration combinations, CPU replacement during a
suspended callback, instruction execution, BasicBlock simplification,
solver and LLVM remain separate. Frozen ADR-095 and older evidence keep
their bytes and original proof boundaries.
