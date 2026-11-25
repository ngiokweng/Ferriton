# IR/NOP native model review

The direct path invokes pinned Context::processing or Context::buildSemantics.
The second path independently sequences common IR stages and the NOP helper
using public native primitives. Each finite scenario includes two calls on
the same Context/Instruction. Both paths use the same fixture/serializer and
native decoder, LEA, symbolic factory, CPU and AST implementation. Exact
complete equality is evidence for choreography; it is not an independent
decoder, symbolic engine or graph implementation.

Python checks all attempt boundaries, distinct unconfigured guards, next-label
u64 wrap, initialized 16-byte snapshots and absence of path pushes. Successful
attempts additionally check returned faults, pre-IR effect clearing, preserved
thread/prefix/condition-taken/undefined metadata, sticky instruction taint and
old expression detachment. Successful NOPs check PC taint clearing.

For callback mode 0, Python also checks masked PC arithmetic, ARM's bit-0
physical-PC behavior, live Thumb transition, mode expression/write cleanup,
PC concretization and retained symbolic-PC value/comment. Mode 0 still has
logging callbacks; the frozen result's phrase "hook-free" means no mutating
or failing hook logic. Unknown dispatch has an unchanged physical-state
assertion only in this mode: pre-IR read callbacks can otherwise change PC
even though no instruction executes.

Callback modes patch/read-fail, write-fail, simplify-fail, replace with a
symbolic root, allocate a nested distinct expression, or replace with an odd
constant. Callback exceptions, ID gaps, weak registry lifetimes, sticky
suppression and expression/publication ordering are retained in full native
rows and decomposition/repeat comparisons. Python does not independently
predict every one of those partial states. Memory LEAs are initialized before
pre-IR, but the checker does not independently evaluate their graph payloads.
Native type 0 returns FAULT_UD and still postprocesses. Known non-NOP handlers
are absent from this domain and must not be reclassified as native faults.

Prepared calls decode a NOP before the observed attempt at a nonzero label,
then restore the requested label and apply synthetic operands/sizes/type.
That setup is part of each future scenario transport, not part of prepared
build's semantics. Synthetic memory forms and outsize metadata are never
decoded. Subsequent NOP bytes follow live Thumb mode after odd PC writes;
this keeps both attempts in the characterized NOP domain. No callback throws
from fixture setup. All observed Instructions have explicitly initialized
Thumb and opcode buffers; no copied uninitialized native flag is read.

The fixture serializes physical PC, Thumb, PC taint, symbolic PC owner, live
expression registry (in explicitly sorted ID order), path count and retained
expression handles in addition to complete defined instruction snapshots and
ordered callback rows. Mode bits are fixed request inputs, not separately
serialized state; callbacks do not change those bits in this matrix. Sorting
the registry is an explicit fixture observation, not normalization of compared
rows. No final instruction/effect/callback row is masked.

Coverage is selected, not Cartesian. All base mode/seed subsets are covered;
callback and synthetic-memory combinations use smaller selected subsets.
There are no HINT, block/scoped/nested execution, arbitrary ISA, same suspended
alias mutation, active lifecycle, allocation-failure or full destructor-lifetime
claims. The tests establish no new Rust diff, gate or performance result.
