# LEA segment arithmetic contracts

Research for the proposed ADR-094 `lea-segment` planning unit. All native
references below use Triton commit
`0ff0315021c416995e169334b25eb84f818caaeb` in
`rust/oracle-native/triton-pinned/`; they describe source behavior, not a
completed Rust implementation or a measurement.

## Primary sources and the existing gap

| Source relative to the pinned checkout | Contract |
| --- | --- |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:1262-1309` | LEA width selection, base/index construction, optional segment addition and final publication. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:928-956` | A register AST performs its concrete callback-enabled read before looking up the current symbolic expression; operand decoration follows. |
| `src/libtriton/context/context.cpp:1057-1060` | The Context facade checks its symbolic engine but ignores its `force` argument. |
| `src/libtriton/includes/triton/symbolicEngine.hpp:305` | The engine overload defaults `force` to true. |
| `src/libtriton/arch/architecture.cpp:113-121` | Register validity is determined by the current CPU and the stored register ID. |
| `src/libtriton/arch/arm/arm32/arm32Cpu.cpp:155-157` and `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:244-246` | Both ordinary registers and flags are valid register IDs. |
| `src/libtriton/ast/astContext.cpp:998-1015` | Zero sign extension returns its child; other extensions initialize an SX node and may constant-fold it. |
| `src/libtriton/includes/triton/ast.hpp:88` and `src/libtriton/ast/ast.cpp:3280-3320` | SX extension count and result width use unsigned 32-bit arithmetic; its value uses fixed 512-bit arithmetic. |
| `src/libtriton/ast/ast.cpp:72-76,487-514` | Width-derived masks and equal-width bitvector addition. |
| `src/libtriton/callbacks/callbacks.cpp:218-238,246-263` | Memory-read refresh follows each successful callback; concrete suppression clears only after successful completion. |
| `src/libtriton/arch/memoryAccess.cpp:17-41` and `src/libtriton/arch/bitsVector.cpp:17-19,45-47` | A default memory operand has a one-bit range; widths below eight skip LEA construction. |

The current shared Rust builder is
`rust/ast-foundation-unit/src/port.rs:1850-1916`
(`SymbolicRegistry::init_lea_ast_with_reader`). It builds base/index/
displacement but omits segment addition. Its callers already serve the
plain registry, owning Context and scoped Context facades. Existing implicit
segment inputs in load/store helpers are a different contract: those read
segment/base/index in that order without constructing segment arithmetic.
Do not replace that sequence with the LEA construction sequence.

Primary upstream source:
[native LEA builder](https://github.com/JonathanSalwan/Triton/blob/0ff0315021c416995e169334b25eb84f818caaeb/src/libtriton/engines/symbolic/symbolicEngine.cpp#L1262).

## Construction, validity and publication

For an operand with at least eight bits, the engine chooses its working LEA
width from the valid base register, otherwise the valid index register,
otherwise the displacement's nonzero width, otherwise the architecture's
GPR width. PC-relative input replaces the base value but does not change
that width-selection rule. It builds the PC/base expression, scaled index
and displacement, honoring the index's subtraction property. It then adds a
valid segment register AST to the sign-extended working LEA. The final width
is the segment AST width when the addition succeeds.

The validity test uses IDs, not a special ARM segment-register class. A
manually supplied ordinary ARM register or flag can therefore be a segment.
INVALID and foreign-architecture IDs are skipped. Normal decoded ARM
operands do not automatically supply such a segment. The proposed observer
should use real immutable CPU metadata for the current architecture and a
real foreign CPU's metadata for skip cases; it must not invent enum casts
or malformed range/parent metadata.

Callback-enabled register reads occur in separate construction stages:
base, index, then segment, omitting an absent/invalid register and skipping
the base read when PC-relative input is nonzero. Reusing the same register
in multiple fields still performs each applicable read. Each callback can
change the physical value or symbolic owner before `getRegisterAst` selects
its result. Earlier physical/symbolic mutations survive a later failure.
The two arguments of the segment `bvadd` are not a portable C++ argument-
evaluation-order guarantee. Their private factory work must not be used to
claim an additional observable callback order.

Only after every applicable read and AST factory succeeds does the engine
replace the memory operand's LEA handle. It updates the numeric address
only when the old address is zero or engine `force` is true, using the low
64 bits of the evaluated final LEA. A failure retains the old handle and
address. Engine `force=false` still performs reads and builds a replacement
LEA; it only preserves a nonzero numeric address. Context `force=false`
still takes the engine default `true`. Widths one through seven return
without callbacks, AST replacement or address changes. An unconfigured
Context fails its symbolic-engine check before entering that no-op body.

## Unsigned extension wrap is observable

The segment extension count is `seg.getBitSize() - bitSize` in `uint32`.
When a segment is narrower than the working LEA, this underflows modulo
2^32. It does **not** necessarily raise an oversized-extension error:
`SxNode::init` adds the child width in `uint32`, wrapping back to the
segment width before checking the 512-bit limit. Its evaluator masks to
that wrapped width. For a canonical narrower segment the arithmetic
therefore truncates the working LEA to the segment width before addition.
For a wider segment it sign-extends using the working LEA's sign bit.
Equal widths take `AstContext::sx(0, child)` and retain that child.

This path allocates a fixed-count SX/integer node pair; it does not allocate
a bit array whose length is the wrapped extension count. The evaluator
uses fixed `uint512`, and its mask shift uses the already wrapped canonical
result width. Safe proposed probes include AArch64 X/W combinations and
one-bit flag segments; keep all actual node widths in 1..512. A resulting
SX integer child can still contain the large wrapped count, affecting its
representation and hash. Comparing only numeric values misses this trap.
Do not substitute zero extension, extraction-only graph structure, a checked
subtraction error or a saturated extension count.

## Symbolic values, failures and memory refresh

Symbolizing a segment makes the final LEA symbolized even when its current
value equals a constant. Updating that variable can change an already
retained LEA's evaluation without refreshing the operand's numeric address.
Concretizing/replacing the register can instead leave a retained old graph
anchored to its previous symbolic expression. A rebuilt LEA reads the
current owner. Observe both old and new nodes, widths, values, symbolization
and pointer equality; factory identity can differ under constant folding.

A throwing register callback leaves register-read suppression active, so a
retry skips that callback. If it fails during the refresh after a memory-
read callback, memory-read suppression also remains active; a retry can
skip both dispatch and refresh. The pending read's address/value ordering
must retain the already established Context LEA contract. Record every row
from real mutable memory operands, rather than projecting away the LEA or
computing segment observations from a cache.

The proposed matrix should cover both targets, Context/engine/scoped
facades, default/equal/wider/narrower segment widths, positive/negative
working LEAs, carry/wrap, PC-relative input, absent/foreign/valid fields,
same-register fields, initial zero/nonzero addresses and both force values.
Include concrete and symbolic segments, live variable updates versus
concretization, selected constant-folding cases, failures in each applicable
read stage, committed mutations and sticky retry, memory refresh with zero/
one/two callbacks, and one-to-seven-bit operand no-ops. Keep the fixture
schema finite; strings are JSON transport, not regex or Unicode indexing.
Malformed JSON and strict bool/int validation belong to the adapter proof.

The concrete observer retains a separate `variable_anchor` node obtained
from `AstContext::variable(variable)` immediately after symbolization.
Keeping only `SharedSymbolicVariable` metadata would not keep that node
alive: `valueMapping` stores a weak node (`astContext.hpp:61`), and
`AstContext::collect` only anchors nodes at depths divisible by 10,000
(`astContext.cpp:45-62`). A Context write in the first callback can remove
the last symbolic register root before any successful LEA is published.
The explicit finite anchor makes later value queries and the deliberate
variable update defined even on that failure path. This is a fixture owner,
not evidence that arbitrary metadata handles keep native AST nodes alive.
The independent model assumes exactly this retained node and models its
live value separately from the current symbolic register owner.

`lea-segment-planning/corpus.py` independently derives ordered event rows
and the first sixteen fields of every nineteen-field state row, including
values, widths, symbolization, extension counts, retained-node identity,
physical state, variable values and symbolic ownership. It does not derive
the final SMT representation, native hash or AST depth. Those three fields
remain in the full native observations and later exact Rust regression
cases; repeated native equality of them does not expand the independent
model's proof domain. Shape 10 supplies a real foreign-architecture segment
and gates snapshot reads and failure writes with current-CPU validity.

This bounded unit does not establish arbitrary decorated segment widths,
mutated or invalid register metadata, all operand extension/shift/vector
combinations, all memory modes, allocation failure, destructor reentry,
cross-context AST ownership, ARM instruction execution, solver or LLVM
behavior. Previously measured no-segment cases and frozen evidence keep
their original boundaries and bytes.

## Why the other candidates remain separate

`Context::setConcreteState` (`context.cpp:449-479`) copies a same-target CPU,
then concretizes all receiver memory/register symbolic roots. Native CPU
assignment copies the donor's callback pointer (`arm32Cpu.cpp:84-106`,
`aarch64Cpu.cpp:61`), whose callback object retains its donor Context
reference (`callbacks.cpp:17`). Later receiver CPU reads dispatch callbacks
against that donor, and memory refresh uses the donor's symbolic engine.
The current Rust Context embeds callbacks and suppression in the owner,
without a separate donor Context handle. Cloning values alone loses this
observable routing; keeping a donor alive requires a distinct ownership
design. ARM32 assignment also retains receiver Thumb/IT/decoder state,
because its copy helper does not assign those fields. The native ARM32 copy
constructor does not initialize all omitted scalar/handle fields; do not
use it as a safe oracle shortcut.

BasicBlock simplification is not an independent leaf. Native
`SymbolicSimplification::deadStoreElimination`
(`symbolicSimplification.cpp:226-249`) creates a temporary Context, invokes
that CPU-state copy and processes the block before slicing expressions.
It therefore needs both donor routing and ARM execution semantics. Active
reset/reselection additionally invalidates suspended native objects and
requires its already deferred explicit lifecycle policy. Segment LEA
arithmetic can close an existing shared-builder gap without those designs,
a new dependency, source activation or unsafe code.
