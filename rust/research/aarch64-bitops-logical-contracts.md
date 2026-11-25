# AArch64 scalar logical handler contracts

Research for the F4 bit-manipulation capability, 2026-11-25. Primary source
is pinned Triton `0ff0315021c416995e169334b25eb84f818caaeb`; paths below
are relative to `rust/oracle-native/triton-pinned/src/libtriton/`.
These are scalar W/X contracts. Native vector branches are recorded here
as exclusion evidence, not a claim that the Rust capability supports SIMD.

## Dispatch and values

`includes/triton/aarch64Specifications.hpp:90` defines the ordered native
instruction enum. The numeric values are AND=14, BIC=18, EON=70, EOR=71,
ORN=216, ORR=217 and MVN=472. ANDS and BICS are flag-setting forms of AND
and BIC, not separate native semantic IDs. The Capstone mappings are in
`arch/arm/aarch64/aarch64Specifications.cpp:385`, `:390`, `:407`, `:620`,
`:624`, `:1204`, `:1208` and `:2246`. Decoder flag metadata is copied from
`detail->arm64.update_flags` at `arch/arm/aarch64/aarch64Cpu.cpp:426`.

| Handler source in `arch/arm/aarch64/aarch64Semantics.cpp` | AST | Expression comment |
| --- | --- | --- |
| `and_s:1253` | `bvand(src1, src2)` | `AND(S) operation` |
| `bic_s:1415` | `bvand(src1, bvnot(src2))` | `BIC(S) operation` |
| `eon_s:2280` | `bvxnor(src1, src2)` | `EON operation` |
| `eor_s:2303` | `bvxor(src1, src2)` | `EOR operation` |
| `mvn_s:4891` | `bvnot(src)` | `MVN operation` |
| `orn_s:4980` | `bvor(src1, bvnot(src2))` | `ORN operation` |
| `orr_s:5003` | `bvor(src1, src2)` | `ORR operation` |

AND, EOR and ORR additionally extract bits 63:0 for native destination
VAS size qword; scalar W/X registers have no vector arrangement. A scalar
validator must reject vector operands instead of reusing the scalar result
as apparent SIMD coverage.

## Observable order

For every binary handler, read source 1 with `getOperandAst(inst, src1)`,
then source 2. Construct the AST, create the destination expression, then
set destination/expression taint to source-1 taint OR source-2 taint. MVN
reads only its source and uses `taintAssignment(dst, src)` after creating
the expression. None reads the old destination. All finish through
`controlFlow_s:455`: create the PC expression from `inst.getNextAddress()`
with comment `Program Counter`, then untaint PC/expression.

Only AND and BIC consult `inst.isUpdateFlag()`. When true, after destination
publication and taint, their flag order is exactly C, N, V, Z:

1. `clearFlag_s:719` creates constant 0/1-bit C with comment `Clears carry flag`,
   then untaints it.
2. `nf_s:743` extracts `high:high` from a reference to the returned destination
   expression, creates `Negative flag`, then copies that parent expression's taint.
3. The same clear helper creates V with `Clears overflow flag`, then untaints it.
4. `zf_s:789` compares an extract `high:low` of that expression reference to a
   same-width zero, creates an ITE of 1/0 with comment `Zero flag`, then copies
   the parent expression's taint.

AND supplies destination operand metadata to N/Z; BIC supplies source-1
metadata. Ordinary decoded W/X operands have matching widths, but prepared
metadata and callback edits can distinguish these choices. Other logical
handlers ignore even a prepared update-flag=true bit. No handler creates
paths or changes condition-taken.

## Factory and callback hazards

`engines/symbolic/symbolicEngine.cpp:689` dispatches operand AST retrieval.
Register retrieval at `:928` always performs a concrete register read first,
even when an existing symbolic owner supplies the AST. Extension takes
precedence over shift, and shift precedes vector-index extraction. The
instruction-aware wrapper at `:960` inserts the resulting AST into the read
set after retrieval succeeds. Immediate retrieval similarly supplies the
ordinary immediate effect. Use the existing Rust `input_at`/`input_live`
factories to preserve these metadata transforms and effect timing.

Register-expression creation at `symbolicEngine.cpp:1116` performs subregister
insertion, symbolic allocation/simplification, assignment to the parent
register (including concrete synchronization), written-register insertion,
then instruction expression attachment. A W-register result may therefore
have a 64-bit parent-expression root; N/Z still use the operand's bit range.
The value used by flags is the actual returned expression, including any
simplification replacement. Preserve completed allocation/assignment/writes
on later callback errors. Do not precompute flag values from the original
operation AST or move taint assignment before expression callbacks.

Existing Rust implementations are in `arm-context-core/src/execution.rs`
(`input_at`, `input_live`, `expression_live`, `flag_live`, `execution_pc`),
`arm-context-core/src/lib.rs:933` (`create_register_expression_live`) and
`execution_controlflow.rs:272` (TST's matching C/N/V/Z ordering). Reuse their
fallible live-handle stages; callback mutation can shorten prepared operands,
so reacquisition must stay checked. Frozen corpora prove only their finite
inputs, not arbitrary prepared metadata or aliasing.
