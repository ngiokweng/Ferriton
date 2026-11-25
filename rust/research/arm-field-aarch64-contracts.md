# AArch64 field and extension contracts

Primary source: pinned Triton `0ff0315021c416995e169334b25eb84f818caaeb`,
`rust/oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp`
(line numbers below), and `includes/triton/aarch64Specifications.hpp`.
This records source contracts for the combined F4f workload capability; it
does not claim coverage of arbitrary prepared operands or full ISA bitmasks.

## Native handler inventory

The enum starts at INVALID=0 (`aarch64Specifications.hpp:90-91`), yielding
SBFIZ=465, UBFIZ=466, SBFX=467, UBFX=468, BFI=469, BFXIL=470,
SXTB=479, SXTH=480, SXTW=481, UXTB=483 and UXTH=484
(`aarch64Specifications.hpp:558-577`). Actual dispatch is at
`aarch64Semantics.cpp:279-280,395-396,429-431,435-436,444-445`.
BFM=17, SBFM=265 and UBFM=399 exist in the enum but have no dispatch cases;
support must follow decoded aliases rather than promise those base IDs.

## Operand reads, ASTs and publication

In the formulas, N is destination width, p is lsb, q is field width,
s is the source AST and d is the old destination AST.

| Handler | Exact tree and source-read order |
| --- | --- |
| BFI (`1345-1380`) | Read source, then old destination. Concat optional `extract(N-1,p+q,d)` when p+q<N, then `extract(q-1,0,s)`, then unconditional `extract(p-1,0,d)`. |
| BFXIL (`1383-1412`) | Read source, then old destination even when q=N. Start `extract(p+q-1,p,s)`; when q<N prepend `extract(N-1,q,d)` with two-child concat. |
| SBFIZ (`5286-5319`) | Read source. Start `extract(q-1,0,s)`; sign extend by N-(p+q) only when p+q<N; append `bv(0,p)` with concat only when p!=0. |
| SBFX (`5322-5347`) | Read source. `sx(N-q, extract(p+q-1,p,s))`, retaining the zero-length extension operation where reached. |
| UBFIZ (`6462-6500`) | Read source. Vector concat: optional high `bv(0,N-(p+q))`, then `extract(q-1,0,s)`, then optional low `bv(0,p)`. Do not replace with shift/zx. |
| UBFX (`6503-6528`) | Read source. `zx(N-q, extract(p+q-1,p,s))`. |
| SXTB/SXTH/SXTW (`6297-6357`) | Read source. `sx(N-k, extract(k-1,0,s))`, k=8/16/32. |
| UXTB/UXTH (`6725-6764`) | Read source. `zx(N-k, extract(k-1,0,s))`, k=8/16. |

Four-operand handlers fetch lsb/width using immediate metadata and uint32
casts before reads. They never call getOperandAst for these immediates, so
the instruction's read-immediate effect list must stay empty for them.
GetOperandAst dispatches register reads to getRegisterAst
(`engines/symbolic/symbolicEngine.cpp:689-696`). Existing Rust `input_at`
preserves register read effects; reading immediate metadata must use
`operand_live` instead (`arm-context-core/src/execution.rs:328-382`).

Every handler publishes via createSymbolicExpression with the exact uppercase
comment `"<MNEMONIC> operation"`; it then updates the returned expression's
taint. Publication dispatches to the register factory for register destinations
(`symbolicEngine.cpp:968-975`). Callbacks and returned replacement expression
roots must therefore precede taint queries. Reuse `expression_live` rather
than update concrete registers or fabricate an expression.

## Taint and control flow

BFI/BFXIL call taintUnion(dst,src) after publication
(`1375-1376`, `1407-1408`). Even full-width BFXIL retains this native taint
union. All other listed handlers call taintAssignment(dst,src), after
publication (`5314-5315`, `5342-5343`, `6310-6311`, `6331-6332`,
`6352-6353`, `6495-6496`, `6523-6524`, `6738-6739`, `6759-6760`).
This is register-level taint, not a per-field projection. Existing Rust
`transfer_taint` already selects those native operations
(`execution.rs:404-415`). Query live taint after callbacks; do not cache it
before expression creation, especially for source/destination overlap.

Each handler calls controlFlow_s after its expression and taint. That
helper creates a PC register expression from inst.getNextAddress(), comment
`"Program Counter"`, then explicitly untaints PC
(`aarch64Semantics.cpp:455-466`). Existing shared Rust `execution_pc`
(`execution.rs:317-325`) is the matching stage. These operations do not
update NZCV, add branch paths or assign conditionTaken in their own bodies.

## Error and decoding traps

All six field handlers reject uint32 `(lsb + width) > destination bit size`
before source/destination reads, with exact message
`AArch64Semantics::<lowercase mnemonic>_s(): Invalid lsb and width.`
(`1353-1354`, `1391-1392`, `5294-5295`, `5330-5331`, `6470-6471`,
`6511-6512`). This sum is native uint32 arithmetic, not an unbounded sum.
No explicit zero-width/lsb check follows. BFI's unconditional p-1 extract
underflows for p=0, unlike BFXIL; decoded valid aliases normally avoid this
path. Width zero and enormous wrapped values can fail in AST construction
after earlier reads. Do not silently fix native behavior or claim those
arbitrary prepared forms from a decoded-workload corpus.

SXTB/SXTH sources can be W registers while destinations are X registers;
SXTW is an X destination/W source alias. Operand validation must not demand
equal register widths across every extension. Preserve actual decoder forms
and scalar register restrictions. Generic native subtraction/AST width errors
for malformed operands remain distinct from the explicitly accepted Rust
migration-domain/malformed-operand guards.

All handlers can fail during reads, AST creation, publication callbacks or
PC publication; preceding state/effects remain. A PC callback failure after
destination publication must retain the destination change and its taint.
Native expression factories, common IR filtering and register alias handling
remain shared dependencies, not shortcuts within the new handlers.
