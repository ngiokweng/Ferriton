# Numeric and shared architecture contracts

ADR-008 checkpoint, 2026-11-21. Original Triton commit:
`0ff0315021c416995e169334b25eb84f818caaeb`. The numeric implementation is
[numeric-unit/src/port.rs](../numeric-unit/src/port.rs). The plain CPU library
targets subsequently reached [ADR-009](../cpu-integration/README.md); the broader
shared value types subsequently reached [ADR-010](../architecture-values-unit/README.md).
The broader CPU facade and decoder integration below remain designs.

## Numeric boundary and original behavior

`BitVector` holds a declared width (1..512) and an unsigned evaluated value.
Construction masks to that width. `UnaryOp` covers identity, negate and not;
`BinaryOp` covers 17 wrapping arithmetic, bitwise, shift and division operations.
All numeric methods use `num-bigint`/`num-traits` and never invoke the original
or Python. The generated bridge and Python JSON parser are verification transport.
The existing crates are a partial primitive fit; the port supplies source-specific
width reduction, sign conversion and zero-divisor behavior.

Primary sources in `../Triton/src/libtriton/`:

| Rule | Source / characterization requirement |
| --- | --- |
| Constructor masks, rejects 0 before >512 | `ast/ast.cpp:2159,2168`; observe invalid left before invalid right |
| Wrapping add/sub/mul, unary neg/not | `ast/ast.cpp:490,738,845,949,1673`; every width and carry/sign boundaries |
| Native OR accepts mismatched widths and leaves result unmasked | `ast/ast.cpp:1004,1012`; its width check compares child 0 to itself. A width-1 OR width-8 can evaluate to 129, retaining width 1. Preserve this source quirk. |
| Other binary operations reject mismatched widths | Each selected node's `init`; record exact TypeError messages |
| Shift counts narrow to u32, then act on fixed uint512 | `ast/ast.cpp:613,701,1382`; `includes/triton/uintwide_t.h:1948,2012`; include 2^32+n, width boundaries, 511/512/513 |
| Arithmetic right shift saturates using declared sign | `ast/ast.cpp:626`; shift zero returns raw value, positive shifts start with a width mask |
| Unsigned divide by zero returns mask; unsigned remainder returns numerator | `ast/ast.cpp:1727,2001` |
| Signed divide by zero returns 1 for negative numerator, otherwise mask | `ast/ast.cpp:1178`; minimum/-1 wraps |
| Signed remainder follows dividend; signed modulo uses two remainders | `ast/ast.cpp:1543,1608`; `((a % b) + b) % b`, returning numerator on zero divisor |
| Signed modulo's intermediate addition wraps at 512 bits | `ast/ast.cpp:1571`, `includes/triton/tritonTypes.hpp:98`; at width 512, 2 modulo (2^511-1) evaluates to 0 in this build |
| Native signed conversion fills upper bits only when declared sign is set | `ast/ast.cpp:3498`; retain fixed-512 signed cast behavior |

The oracle uses the existing non-Boost build. Its pyd hash and eight source hashes
are in [numeric-oracle.json](../semantics-planning/numeric-oracle.json).
The adapter observes constant input operations and numeric values/width/errors.
It does not establish graph identity, printers, hash/depth, mutation or arbitrary
expression-composition equivalence. Those observations belong to the AST corpus.
Do not reuse a constant-only proof to claim the entire native wide-integer library
or AST implementation is migrated.

## Proposed shared CPU and type boundary

1. **Completed under ADR-009:** supply plain Rust library targets for the verified CPU source files, following
   `arm-operands-core`. Keep generated PyO3 module entry points out of dependency
   paths: depending on two verification crates currently duplicates `PyInit__native`.
   Preserve JSON scenario exports and existing corpus hashes. The completed
   integration retains all six corpora, including numeric values.
2. Introduce explicit architecture/register identifiers and register metadata
   before a common concrete-CPU facade. Do not interchange the two current opaque
   Register wrappers. Metadata includes native ID/parent/range/mutability and ARM
   operand properties. A register's metadata parent and its actual backing storage
   can differ: ARM32 flags share APSR, while current AArch64 W writes preserve the
   upper X half. Reuse verified CPU operations, not guessed ISA rules.
3. The concrete facade accepts typed register IDs, u64 addresses and fixed-width
   values. Keep memory-size validation, little-endian bytes, u64 address wrapping,
   clear/Thumb/IT/exclusive-tag behavior and precise error/mutation order. Do not
   silently wrap rejected CPU writes just because numeric construction masks.
4. **Values completed under ADR-010:** keep AST-independent register/immediate/range definitions below the graph core.
   Original `Register` inherits `BitsVector` and `ArmOperandProperties`
   (`includes/triton/register.hpp:40`). `Immediate` additionally has integer and
   floating constructors, size inference, copy and native ordering
   (`arch/immediate.cpp`); decoder JSON does not prove those APIs fully ported.
   Their bounded native characterization now covers explicit/default/copy values,
   inherited mutations and native comparisons/formatting. `RegisterSource` models
   CpuInterface metadata construction; the verification resolver uses both CPU
   targets and checks all 997 AArch64 and 21 ARM32 specifications. CPU wrappers
   remain distinct, and decoder/facade adoption is a separate integration.
5. Put AST-bearing `MemoryAccess`, instruction effects and expression references
   inside the coupled core. Memory's `leaAst` is real shared graph state
   (`includes/triton/memoryAccess.hpp:64`); instruction load/store/read/write sets
   and symbolic expressions contain graph references
   (`includes/triton/instruction.hpp:78-87,125`). Their ownership cannot be replaced
   with dummy IDs, absent fields or a serde_json value. Native ordering/copies and
   the inactive slots of `OperandWrapper` need characterization before selecting
   an idiomatic Rust representation (`includes/triton/operandWrapper.hpp:41-50`).
6. Keep callback dispatch in the Context/engine layer. Callbacks receive Context,
   typed registers/memory, uint512 values or mutable replacement ASTs
   (`includes/triton/callbacks.hpp:46-75`). Characterize registration/removal,
   per-kind recursive guards and reentry; avoid holding exclusive RefCell borrows
   across callback calls. No inert callback placeholder belongs in CPU contracts.

Intended dependency direction: numeric + operand properties -> concrete CPU and
AST-independent types -> coupled AST/expression/AST-bearing architecture core ->
Context callbacks / symbolic/path/taint engines -> ARM semantics. A node in this
diagram is an interface boundary, not a promise of a separate crate. The graph
ownership representation remains subject to wave 2's lifetime/aliasing probes.

## Completed CPU checkpoint and next unit

ADR-009 exposes both CPUs through plain Rust targets and exercises them together in one
Rust consumer while retaining the existing register wrappers and scenario APIs.
Do not invent shared Register/MemoryAccess/Instruction behavior in that integration.
Locked workspace checks, both CPU gates and the shared-property gate,
unchanged prior corpora, full-corpus shadows and exact native ARM32 probes all
pass; see the [checkpoint](../cpu-integration/README.md). Shared
range/register/immediate values subsequently passed their own
[checkpoint](../architecture-values-unit/README.md): 2,049 cases, gate 12/12.

**Completed under ADR-011:** the [binding-free value target](../architecture-values-core/README.md)
compiles the same value implementation without its Python parser/private CPU
resolver. Both CPUs implement RegisterSource from their metadata tables, with
dependency direction properties -> values -> CPUs. A native Rust consumer checks
1,038 native observations, all register metadata and both lookup error messages.
Four gates, locked workspace checks, full-corpus shadows and provenance audits
pass; all seven corpora are retained. See [the checkpoint](../value-integration/README.md).

The common concrete CPU facade and typed decoder adoption completed under
[ADR-012](../concrete-cpu-unit/README.md). It preserves the contract in items 2/3
while retaining the original architecture-specific CPU handles and legacy JSON
shapes. The next graph/AST work must keep AST-bearing operands, shared ownership
and Context callbacks in the coupled core. Optional solver/LLVM decisions remain
separate.
