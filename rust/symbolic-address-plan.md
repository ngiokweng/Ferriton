# ARM effective addresses and symbolic-index memory: implementation checkpoint

ADR-039 is the implementation checkpoint after the completed fixed-address
`MEMORY_ARRAY` unit (ADR-038). It characterizes and implements the smallest unit that can
reuse the existing AST, register and byte/array memory models without claiming
ARM instruction execution.

## Next unit and boundary

| Order | Unit | State / scope |
| --- | --- | --- |
| Prior dependencies | AST graph, modes, register state, byte memory, array memory, ARM CPU metadata | Implemented and retained; all prior recordings remain frozen. |
| Next, wave 3a | **ARM memory LEA and symbolic array reads** | Implemented unit: base/index/scale/displacement `MemoryAccess::initLeaAst`, symbolic register references, and fixed-address `SYMBOLIZE_LOAD` array indexes. |
| Later wave 3a | Engine copy/removal and remaining native memory-area overloads | Separate ownership and API characterization. |
| Later waves 3b-5 | Taint, callbacks, IR/instruction families, solver/LLVM and unified library | Require independent plans and approvals. |

The proposal is deliberately narrower than a full ARM executor. It does not
port the decoder, semantic dispatch table, symbolic stores, writeback,
implicit instruction effects, branch/path behavior, callbacks, taint, or solver
services. The planning observer includes those behaviors as evidence for later
units; the next implementation consumes only direct base/index/scale/
displacement LEA state and symbolic array reads. Decoder-specific shifts,
extension, negative indexing, PC-relative addressing and segments remain
outside this unit.

## Native evidence

The planning observer in `symbolic-address-planning/observe.py` calls the pinned
Triton Python module and serializes every AST, memory operand, register read and
write, load/store access and symbolic-expression state. Its exploratory corpus
has **18 scenarios**, evenly split across ARM32 and AArch64, each repeated **10**
times with byte-identical output. It performs **120 operations per corpus run**.
The exact implementation subset is separately frozen as eight cases
(four per architecture), **68 operations**, in
`symbolic-address-planning/bridge-inputs.jsonl`.

The cases cover:

- concrete and symbolic base/index LEA construction, displacement and scale;
- live symbolic-variable updates and retained LEA ASTs;
- array loads and stores with symbolic effective-address indexes;
- `ONLY_ON_SYMBOLIZED` filtering of implicit address-register reads;
- pre/post-index writeback and the resulting base-register expression;
- ARM32 negative shifted indexes and AArch64 `wN` sign-extended indexes;
- default bitvector memory with a symbolic base; and
- zero/unaligned memory sizes, invalid registers and failed disassembly.

The exact native errors, source hashes and repeatability checks are recorded in
[the validation report](symbolic-address-planning/validation.json). The
selected source contract is in
[symbolic-address-contracts.md](research/symbolic-address-contracts.md).

## Implemented Rust boundary

The thin `symbolic_address.py` adapter is recorded in
`symbolic-address-unit`; the existing `MemoryAccess` and shared registry
interfaces were extended only where required to carry a typed optional LEA node
and ARM register-derived address width. The implementation reuses the existing
`RegisterState`, AST factories, memory-array select logic and concrete CPU
storage. It preserves:

1. LEA construction order and bit widths (32-bit ARM32, 64-bit AArch64);
2. base/index register references, scale, displacement and live variable updates;
3. address versus LEA value and retained symbolic LEA references; and
4. symbolic load index shape when `SYMBOLIZE_LOAD` is enabled or disabled.

The bridge remains verification-only. No production ARM instruction dispatcher
or new backend is introduced by this unit. The implementation checkpoint in
[symbolic-address-integration/README.md](symbolic-address-integration/README.md)
records exact diff, retained replay, gates, shadows and a binding-free ARM
consumer; the benchmark is transport-only.

## Risks and open boundary

The native implementation can also use decoded operand properties that are
not present in a numeric `MemoryAccess` alone: ARM shifts, sign/zero extension,
subtracting indexes, post/pre-index writeback and PC expressions. A Rust port
must not infer these from the final concrete address. The observer records the
full AST and operand metadata, not only evaluated addresses. This unit takes
the direct LEA and array-read subset; decoder-specific properties,
decoded stores, writeback and implicit instruction effects remain separate.

Segment registers and PC-relative accesses are retained as future extensions
because the ARM target has no x86 segment behavior in this corpus. Full
instruction semantics, memory copy/removal, area overloads, taint and callback
ordering remain outside this checkpoint.

**Implementation checkpoint:** ADR-039 is complete. Stop before beginning a
new unit; decoder-specific address decorators and instruction effects require
their own characterization and approval.
