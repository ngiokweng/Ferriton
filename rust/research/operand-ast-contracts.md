# Decorated ARM operand AST contracts

This is primary-source research for a proposed single implementation unit.
It introduces no production implementation or claim of native/Rust equivalence.
Native paths below are relative to `rust/oracle-native/triton-pinned`, at
commit `0ff0315021c416995e169334b25eb84f818caaeb`; Rust paths are relative to
the Ferriton repository. The pinned checkout is the reference, rather than
the newer sibling Triton checkout.

## Boundary and precedence

`src/libtriton/engines/symbolic/symbolicEngine.cpp:928` reads the concrete
register before looking up its symbolic owner. It builds either the alias
extract of a reference or a concrete bitvector, then returns the first
applicable decoration: **extend, shift, vector index**, in that order.
Decorations are not composed. `isSubtracted` is not consulted here; LEA
construction handles subtraction separately at `symbolicEngine.cpp:1290`.

`symbolicEngine.cpp:838` builds an immediate bitvector and applies only its
shift. Extend, vector and subtraction metadata on an immediate have no effect.
The instruction overloads at lines 851 and 965 record the finished result
only after AST construction succeeds. Context delegates after checking that
its symbolic engine exists (`src/libtriton/context/context.cpp:755,779`).

## Shifts and additional reads

`symbolicEngine.cpp:700` maps ASR, LSL and LSR to the existing same-width
bitvector shifts with a width-sized immediate count. ROR uses the AST
node-count overload, which has mode-sensitive behavior described below.
Counts are not restricted to architecturally encoded instruction ranges.
Record zero, width minus one, width, width plus one, 255, 256 and UINT32_MAX;
the width-sized bitvector can truncate the original immediate first.

RRX ignores stored immediate/count-register fields and constructs
`extract(width, 1, ror(concat(node, carry), 1))`. It obtains carry through a
new `getRegisterAst(ARM32_C)` call. This keeps carry in the graph when it is
symbolic. Applying this manually to AArch64 reaches an architecture-specific
invalid-register path, rather than an emulated carry (`symbolicEngine.cpp:716`).

ASR_REG, LSL_REG, LSR_REG and ROR_REG read the named register through
`getRegisterAst`, extract bits 7..0 and zero-extend by that register's width
minus eight (`symbolicEngine.cpp:731`). Thus the count is the low byte and
its AST width is the count register's width, which can fail same-width
checks if deliberately combined with a differently sized source. Invalid
count-register IDs and count registers narrower than eight need native error
cases. RRX_REG always throws
`SymbolicEngine::getShiftAst(): ID_SHIFT_RRX_REG is an invalid shift operand.`
The generic default throws `SymbolicEngine::getShiftAst(): Invalid shift operand.`
The normal public register/immediate builders skip INVALID, while setters
reject out-of-range enums, so this generic helper default is not an ordinary
public-path error. RRX_REG is setter-valid and publicly reachable. Keep that
distinction when checking error coverage rather than fabricating invalid enums.

The existing native AST implements ASR sign-fill for counts at or beyond
width (`src/libtriton/ast/ast.cpp:598`), fixed-width LSL masking (line 1367),
and rotate modulo width (line 1120). Reuse the established Rust AST behavior;
do not substitute host-language shifts or rotations.

## Rotation mode and retained graphs

`src/libtriton/ast/astContext.cpp:443` freezes the evaluated node count into
an integer unless `SYMBOLIZE_INDEX_ROTATION` is enabled. With the mode on,
it expands ROR into two shifts, signed modulo and OR. A retained ROR_REG
therefore responds differently to later symbolic count updates in the two
modes. Immediate ROR also uses this overload; its graph shape changes with
the mode even when the value is constant. RRX calls the integer-count
overload and retains its rotation node independently of this mode.

`rust/ast-foundation-unit/src/port.rs:5042` already provides `bvror_node`,
and `rotation_node` at line 5064 implements both native modes. Its explicit
factory order preserves the MSVC native first-error behavior. Use these
factories, together with existing constant-folding/optimization modes, so
printing, hash, levels and symbolization remain shared contracts.

## Extension and vector extraction

`symbolicEngine.cpp:803` extracts 8, 16, 32 or 64 low bits, applies zero or
sign extension by the **stored extension amount**, then shifts left by the
stored immediate using the resulting width. Its shift-type enum is ignored
when extension wins precedence. An 8-bit source with UXTX must fail the
extraction; do not silently widen first.

`src/libtriton/arch/arm/armOperandProperties.cpp:173` sets that stored amount
to unsigned `destination_bits - source_bits`. It mutates before validating
overflow or destination width. A caught setter failure can leave a changed
amount; the AST reader must consume retained metadata rather than rerun the
setter. `rust/arm-operands-unit/src/port.rs:129` preserves this already.
Zero-amount `sx`/`zx` and whole-width extraction return the input directly
(`astContext.cpp:820,998,1044`), so extra wrapper nodes would change observations.

`symbolicEngine.cpp:793` computes lane width as `getVASSize() * 8`, and
`low = vector_index * lane_width`, `high = low + lane_width - 1` using native
unsigned arithmetic. Only index `-1` or VAS size zero skips extraction.
Other negative indexes are not rejected here. Preserve the native extract
error ordering (`ast.cpp:2489`) rather than introducing lane validation.

VAS size is the existing table's value, not a newly inferred element width.
For example, 16B/8H/4S/2D return 16 bytes; 8B/4H/2S/1D/**1Q** return 8 bytes
(`armOperandProperties.cpp:106`). The existing Rust table matches this at
`rust/arm-operands-unit/src/port.rs:82`. A VAS/index combination's extraction
can fail even when its textual arrangement looks plausible.

## Callbacks, errors and ownership

Both real CPU getters dispatch GET_CONCRETE_REGISTER_VALUE before reading
physical storage or checking the register ID
(`src/libtriton/arch/arm/arm32/arm32Cpu.cpp:635` and
`src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:646`). Since symbolic-owner
lookup follows that read, a callback may change physical storage or symbolic
ownership before the source node is selected. Construction of that source
node finishes before an additional count/carry read begins. A later read
can change the physical source while a previously constructed constant keeps
its old value, or can mutate an owner reached by a retained reference.

The callback dispatcher suppresses same-kind reentry and leaves `mget` set
when a callback throws (`src/libtriton/callbacks/callbacks.cpp:237`). Record
ordered read events, nested reads, errors during source/count/carry reads,
subsequent suppressed reads, callback symbolization/concretization and
retained-node evaluations. Building every node after reading all concrete
operands would lose these transitions. The existing Context's scoped read
boundary must be reused without holding a registry borrow across callbacks.

## Real decoder inputs and dependency fit

These pinned test fixtures provide concrete encodings without an assembler:

| Hex bytes | Fixture text | Primary source |
| --- | --- | --- |
| `5102a0e1` | `asr r0, r1, r2` | `src/testers/arm32/unicorn_test_arm32_data_arm.py:61` |
| `1102a0e1` | `lsl r0, r1, r2` | same file, line 73 |
| `7102a0e1` | `ror r0, r1, r2` | same file, line 95 |
| `6100a0e1` | `rrx r0, r1` | same file, line 103 |
| `20c0228b` | `add x0, x1, w2, sxtw` | `src/testers/aarch64/unicorn_test_aarch64.py:86` |
| `2dd862f8` | `ldr x13, [x1, w2, sxtw #3]` | same file, line 407 |
| `2a3c040e` | `mov w10, v1.s[0]` | same file, line 1137 |

Use disassembly plus operand AST construction, without executing instructions.
ARM32 decoder metadata assigns RRX's implicit one and maps register-count
IDs (`arm32Cpu.cpp:451`); AArch64 populates extension destination width,
shift, VAS and index (`aarch64Cpu.cpp:513`). Observe the actual decoded
properties rather than assuming a fixture's annotation is the output contract.

The existing shared `Register`/`Immediate` expose `ArmOperandProperties`
(`rust/architecture-values-unit/src/port.rs:198,314`). The registry currently
produces an undecorated source at `rust/ast-foundation-unit/src/port.rs:1910`;
Context supplies callback-read concrete values at
`rust/arm-context-core/src/lib.rs:325`. All needed AST kinds, numeric values,
modes and real CPU implementations already exist in the binding-free cores.
No new production crate or external Rust dependency is required. PyO3/JSON
would remain a characterization transport, not the production interface.

## Proposed single unit and proof obligations

Extend existing register/immediate AST construction with shared decoration
factories and callback-aware reads of count/carry. Route existing LEA reads
through that same register path so decoded shifts/extensions acquire their
normal effects. Segment addition, instruction execution, simplification
callbacks and callback-list/lifecycle mutation remain later contracts.

Before implementation, freeze native observations for every shift/extend
enum and VAS value, source/count width mismatch and error, decoration
precedence, immediate-only behavior, symbolic sources/count/carry, retained
updates, mode combinations, both CPUs, callback order/failure/reentry, and
the real decoded fixtures above. Include read-effect publication only after
success if instruction overloads are included in the approved boundary.
Then approve a concrete plan before bridge/record and production changes;
implementation requires exact diff, native/Rust retained replay, shadow,
benchmark and gate through rust-anything.

## Analyzer transport risks

The ready `operand_ast.py` adapter has no external migration dependency,
kept unit or blocked unit. Its high `string-offsets` samples are tuple
`.index()` lookups of complete decoded ASCII enum strings, not offsets into
user text. Python compares the entire string; Rust can match the same literal
names without translating UTF-16/UTF-8 positions. The high `unordered-iteration`
sample is dictionary-key set equality: key iteration order does not reach the
output. Match the exact five decoded keys while accepting arbitrary JSON key
order. See `operand-ast-planning/adapter/operand_ast.py:40,42,45,49` and the
analyzer's stored `analysis.json` for its precise samples.

Strict Python integer-token semantics still matter: bool and floating zero
are invalid fixture arguments, integer `-0` is valid, escaped keys decode
before comparison and duplicate JSON keys use the final value. The frozen
invalid and alternate transport inputs cover these distinctions. Reuse the
retained adapters' strict JSON parser rather than converting every number
through floating point. Indexing and key-validation exceptions become the
stable invalid-request response; native AST failures remain ordered fixture
observations with their exact messages.

The supplementary native observer adds nonzero source values to all six
decoder fixtures, count/carry read callbacks which replace physical state
or symbolic ownership, and 96 witnesses across CONSTANT_FOLDING,
AST_OPTIMIZATIONS and SYMBOLIZE_INDEX_ROTATION. The original observations
remain unchanged. This does not expand the contract to instruction execution
or to consuming a property object after catching a failed size setter.
