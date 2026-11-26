# ARM execution semantics migration plan

Current checkpoint: solver-free ARM block simplification is complete under
ADR-128; snapshots, donor callbacks, liveness, padding and Context callers form
one capability. All 1,748 new cases and 298,256 final replay cases match;
see [checkpoint](block-simplification-unit/CHECKPOINT.md).
Native ARM routing remains complete under ADR-126, within its finite forms
and native limits. Whole-library migration remains open.

Current delivery granularity and test cadence are governed by
[ADR-112](DECISIONS.md#adr-112-deliver-capabilities-and-test-by-impact) and
[delivery-plan.md](delivery-plan.md). The dependency analysis below remains
reference material; its per-API unit/checkpoint sequence is historical.
Use [MAP.md](MAP.md) for current state and capability claims.
F1 integer data flow (ADR-113) and F2 conditional execution paths (ADR-114)
and F3 ARM32/Thumb program execution (ADR-115) are complete. F4a AArch64 bit manipulation programs (ADR-116) is also complete. Other F4
instruction families remain open; see the
[latest checkpoint](aarch64-simd-unit/CHECKPOINT.md). F4b arithmetic (ADR-117) and F4c conditional selection (ADR-118) are complete. F4d conditional comparison (ADR-119) and F4e ARM32/Thumb integer programs (ADR-120) are complete.

F4f field parsing/packing (ADR-121) is complete across both ARM architectures.

F4g memory (ADR-122) and F4h system/authenticated control (ADR-123) are complete.
F4i native AArch64 SIMD (ADR-124) is complete. All 175 native dispatch IDs
have Rust routes; the checkpoint states finite form/source limits. Remaining
ARM32/Thumb capabilities are subject to the next inventory.

Planning checkpoint: 2026-11-21. Scope expansion is accepted by the user in
[ADR-005](DECISIONS.md); the plan and first unit were approved in ADR-006.
[SymbolicVariable](symbolic-variable-unit/README.md) is complete: 2,392/2,392
cases, gate 12/12. [Modes](modes-unit/README.md) is also complete under ADR-007:
4,707/4,707 cases, gate 12/12. [Numeric values](numeric-unit/README.md)
completed under ADR-008: 3,409/3,409 cases, all 512 widths, gate 12/12.
The [plain CPU library integration](cpu-integration/README.md) completed under
ADR-009: both CPU targets link in one consumer, three gates 12/12, workspace
48/48. [Shared architecture values](architecture-values-unit/README.md) completed
under ADR-010: BitsVector/Register/Immediate, 2,049/2,049 cases, gate 12/12,
53 workspace tests. Their binding-free target and CPU metadata boundary subsequently
reached [ADR-011](value-integration/README.md): four gates 12/12 and 57 workspace
tests. [Concrete CPU facade/typed decoder adoption](concrete-cpu-unit/README.md)
subsequently completed under ADR-012: 2,131/2,131 cases, four gates 12/12 and
64 workspace tests. [AST/expression graph design](ast-plan.md) reached the
ADR-013 planning checkpoint. Its binding-free Numeric/Modes/SymbolicVariable
integration subsequently completed under [ADR-014](semantics-leaves-integration/README.md):
three gates 12/12, 10,508 retained cases, 9,530 typed consumer scenarios and
68 workspace tests. The bounded graph/reference adapter and coverage plan then
reached [ADR-015](ast-foundation-plan.md): 662 native scenarios twice and 60
isolated depth probes; no Rust graph implementation is claimed. Its bounded
implementation subsequently completed under [ADR-016](ast-foundation-unit/README.md):
879/879 exact cases, gate 12/12 and the plain core. The next
[17-kind scalar bitvector extension plan](ast-bitvector-plan.md) reached ADR-017:
2,137 native scenarios twice; its Rust implementation is proposed for approval.
No unit is currently claimed. Original: Triton
`0ff0315021c416995e169334b25eb84f818caaeb`.

## Goal and equivalence contract

Extend the existing Rust ARM32/AArch64 library to preserve Triton's instruction
execution, including concrete state, symbolic expressions and ASTs, taint,
path constraints, execution modes, instruction access metadata, callbacks,
faults and observable error/state-change order. Preserve the original's supported
instructions and quirks; do not infer support for the entire ARM ISA. x86/RISC-V
execution remains outside the target.

The current reference build disables Z3, Bitwuzla and LLVM. Native AST evaluation,
symbolization, path construction and instruction processing work without them.
Solver queries, solver-backed simplification and LLVM lifting are separate
capabilities: their inclusion/backend/packaging must be decided and their oracle
enabled before scheduling those units. They do not block the first metadata unit.
No float tolerance, known-difference exception or output normalization is approved.
Retain the current Windows validation target; additional release targets need
their own build validation before promising portability.

## Evidence and analyzer boundary

- [Source inventory](semantics-planning/source-inventory.json) fingerprints 71
  selected implementation/header files, includes their direct Triton includes,
  and lists ARM dispatch entries and direct engine/AST calls with line numbers.
  This is source-derived evidence, not a complete C++ dependency analyzer.
- AArch64 dispatch has **175 case labels / 172 distinct handlers**; ARM32 has
  **92 / 87**. These are migration inventory counts, not instruction variant
  coverage or a claim of full ISA support.
- [Oracle probes](semantics-planning/oracle-capabilities.json) run twice identically
  against the exact local pyd. AArch64, ARM and Thumb NOP all create a PC symbolic
  expression and clear PC taint. Variable widths 0 and 513 throw native errors;
  failed factory calls consume variable IDs. These are capability probes, not
  rust-anything cases or Rust differential results.
- Planning-baseline [analyzer output](reference/semantics-baseline-analysis.json)
  covered three Python adapters; [current analysis](reference/analysis.json)
  covered seven after architecture values; the [current map](ast-planning/port-map.json)
  covers eight after the concrete facade. C++ classes are unsupported by the tool;
  its empty remaining-unit list does not describe the C++ semantics scope. Each
  new bounded unit needs a thin oracle adapter followed by analyze/bridge/record.
- Read [AST/numeric research](research/arm-semantics-ast.md) and
  [engine research](research/arm-semantics-engines.md) before touching covered units.

## Dependency order and checkpoints

```mermaid
flowchart TD
  V[SymbolicVariable metadata] --> A[AST / context / expression references / printers]
  M[Modes] --> A
  N[Width-aware numeric contract] --> A
  A --> S[Symbolic state / path constraints]
  C[Typed ARM CPU / operands / instruction / callbacks] --> S
  S --> T[Taint engine]
  M --> T
  C --> T
  A --> I[IR pre/post processing + ARM semantics]
  S --> I
  T --> I
  C --> I
  I --> L[Standalone Rust library integration]
```

Arrows express required interfaces, not that all nodes can be implemented as
independent crates. AST and SymbolicExpression form a coupled component;
MemoryAccess's LEA AST, instruction expression/access lists and callback Context
reentry also cross the architecture/engine boundary. Resolve these shared type
contracts within the coupled-core checkpoint rather than creating a crate cycle
or declaring a placeholder implementation done.

| Wave | Unit / proposed state | Dependencies, deliverable and completion boundary |
| --- | --- | --- |
| 0a | **Completed: SymbolicVariable metadata** | [Checkpoint](symbolic-variable-unit/README.md): constructor/copy/assignment/getters/setters/formatting/order, native oracle, 2,392 cases, gate 12/12 and full-corpus shadow. Metadata uses std; temporary scenario transport also uses Python JSON through PyO3. |
| 0b | **Completed: Modes** | [Checkpoint](modes-unit/README.md), ADR-007: all 12 declared modes, constructor defaults, copy/assignment, enable/disable and clear. All 4,096 subsets; 4,707/4,707 cases, gate 12/12. Clear does not restore PC_TRACKING_SYMBOLIC. Mode-dependent engine effects remain later units. |
| 1 | **Numeric, CPU integration, shared values, typed metadata and concrete facade completed** | [Numeric](numeric-unit/README.md), ADR-008; [plain CPUs](cpu-integration/README.md), ADR-009; [shared values](architecture-values-unit/README.md), ADR-010; [typed metadata](value-integration/README.md), ADR-011; [concrete facade](concrete-cpu-unit/README.md), ADR-012: 2,131 cases and 64 workspace tests. All eight corpora retained. AST-backed fields stay in wave 2. |
| 2 prerequisite | **Completed: binding-free numeric/modes/variable integration** | [ADR-014](semantics-leaves-integration/README.md): same implementations via plain targets; consumer without Python dependencies; 10,508 cases, three gates 12/12, 9,530 typed scenarios, 68 workspace tests and zero shadow mismatches. |
| 2 | AST/context/representations + SymbolicExpression component; six-kind foundation completed, scalar extension planned | [ADR-016 foundation](ast-foundation-unit/README.md) closes the MemoryAccess/reference type cycle. [ADR-017 scalar plan](ast-bitvector-plan.md) proposes the next 17 kinds, reusing the graph and numeric cores. Preserve cached values, hashes/depth, sharing/parents, real references, representations and deep lifetimes. Other node families, operand/instruction and callbacks remain downstream; no placeholder references or Context. |
| 3a | Symbolic state + path management; blocked on AST and CPU contracts | Variable/expression ID tables, register aliases, byte memory and array modes, effective addresses, concretization, expression creation/access metadata, simplification callbacks, path predicates/constraints. Keep path integration with the engine where the source inherits PathManager. Gate bounded subunits with full state observations. |
| 3b | Taint engine; blocked on symbolic state | Register-parent and byte-memory taint, assignment/union, pointer mode and symbolic byte-expression taint updates. Do not schedule as an independent early leaf. Preserve characterized source quirks. |
| 4 | IR + AArch64 execution; blocked on engines | First integration slice: NOP/PC, then MOV and integer/flags, branches/path constraints, loads/stores/writeback/exclusives, then every remaining dispatch family including vectors. Each slice retains symbolic and taint behavior; count unsupported/unported dispatch entries explicitly. Include IR pre/post mode cleanup, fault behavior and instruction reuse. |
| 5 | ARM32/Thumb execution; blocked on common IR/engines | Reuse the core; characterize conditional AST construction before flag mutation, ARM/Thumb PC/mode exchange, IT state, arithmetic/flags, branches, multi-register and exclusive memory, then every remaining dispatch handler. Preserve old/new symbolic and concrete state across sequences. |
| 6 | Unified binding-free Rust library; blocked on all required units | Wire public APIs, remove verification bridges from production dependency paths, prove zero original-code fallback for the accepted API. Convert essential recordings to Rust regression tests, gate all units, and verify release targets. Retain the original as reference. |

The wave 4/5 family order is a planning order, not blanket approval for multiple
new ports in one turn. Each next unit needs a concrete adapter, risk/coverage
list and user go-ahead. A family requiring more source dependencies is enlarged
and re-planned rather than replacing missing behavior with a concrete-only fast path.

## Dependency fit, kept code and blockers

| Dependency | Rust fit / disposition |
| --- | --- |
| SymbolicVariable, modes primitives | std integers/String/Clone/sets: full primitive fit; source behavior still requires characterization. |
| 1..512-bit numbers | Existing `num-bigint` + `num-traits` (and `num-integer` where needed): **partial**; explicit width masking, signed interpretation, defined zero-division, shift and hash rules required. No replacement arithmetic crate is silently invented. |
| Triton AST, SymbolicEngine, TaintEngine, PathManager | **No verified drop-in Rust replacement**. These are the accepted application-code migration scope, requiring source ports and recordings; generic SMT expressions are not a compatible replacement. |
| Graph ownership and lookup containers | std Rc/Weak/RefCell or arena IDs and collections: **partial design fit**; aliasing, mutation order, weak lifetime, deep drop and observable ordering need validation. No unsafe ownership shortcuts. |
| Capstone | Existing safe binding retained; **partial** version parity (Rust 5.0.6, oracle 5.0.7). Existing finite-corpus equivalence remains the evidence. |
| PyO3 / serde_json | Existing verification transport; keep Python adapters and native oracle helper as testing infrastructure. Production engine APIs must not call the original. |
| Z3 / Bitwuzla / LLVM | Optional in original build; replacement crate fit and platform build are **unresolved for this project**. Source conversion/solver APIs need separate research and oracle configuration before implementation. |
| UI/editor | No applicable units in the accepted library slice. Original Python tests, scripts and unrelated architectures stay as reference/test tooling. |

## First unit specification: SymbolicVariable metadata

Implemented crate: `ferriton-symbolic-variable`, with native Rust
`SymbolicVariable` and a temporary PyO3 `scenario` export. This is a value object,
not a symbolic evaluator or ID allocator. The original implementation has 128
physical C++ lines; the header has 139. Gate size accounting must use configured
C++ implementation sources, not the shorter Python adapter.

Source risks to read: `../Triton/src/libtriton/engines/symbolic/symbolicVariable.cpp:18`
(explicit fields, names, size/error precedence), `:39` and `:50` (copy/assignment),
`:97` (alias independent of name), `:107` (alias-or-name formatting), `:122`
(ID-only ordering). `symbolicEngine.cpp:663` owns ID allocation and is outside
this leaf. The Python wrapper is not a valid independent native constructor.

Recorded characterization covers all three valid variable kinds; widths 0,
1..512, 513 and u32 bounds; explicit ID/origin boundaries; empty/ASCII/Unicode
and embedded-NUL alias/comment strings; independent name/alias/comment;
duplicate IDs, ordering and copy/assignment independence. A native helper should
call the real class directly and expose arbitrary valid constructor fields and
copies. Avoid undefined enum casts; verify embedded NUL through native transport,
because the existing Python getters use null-terminated C strings.

The approved first unit followed this sequence: add the oracle seam and thin adapter,
analyze it, bridge, run original workloads twice and record them; write only the
generated crate's `src/port.rs`, build/diff/bench/shadow/gate, then report exact
counts, adapter benchmark scope and remaining risks. Its gate has now passed and
[validation.json](symbolic-variable-unit/validation.json) preserves the evidence.
The existing three corpora remain unchanged. Modes subsequently reached its own
[ADR-007 checkpoint](modes-unit/README.md). Numeric values subsequently reached ADR-008.
Plain CPU integration subsequently reached [ADR-009](cpu-integration/README.md).
Shared range/register/immediate values subsequently reached [ADR-010](architecture-values-unit/README.md).
Their binding-free target and bounded typed CPU metadata integration subsequently
reached [ADR-011](value-integration/README.md). Concrete facade/typed decoder
adoption subsequently reached [ADR-012](concrete-cpu-unit/README.md).
The [ADR-013 design checkpoint](ast-plan.md) proposed binding-free leaf targets,
which completed under [ADR-014](semantics-leaves-integration/README.md).
The bounded graph/reference adapter and coverage plan now follow separately.

## Validation of this planning checkpoint

Run `python rust/semantics-planning/inspect_scope.py` from the Ferriton root.
It checks original commit/worktree and all 14 prior source fingerprints, writes
the new selected-source inventory, and repeats oracle capability probes. Existing
implementation hashes/corpora must still match the decoder integration checkpoint.
The [planning validation report](semantics-planning/validation.json) records the
71 selected source fingerprints, matching 14 prior source fingerprints, eight
unchanged implementation/configuration hashes and three unchanged corpus hashes.
The adapter map's `--check` passes with no changed upstream adapters.
No production Rust code changed at this checkpoint, so the recorded three-unit
gate/test results remain historical; they are not represented as newly executed.

F4g is complete under ADR-122: [AArch64 memory programs](aarch64-memory-unit/CHECKPOINT.md).
Continue AArch64 system/control/authentication and SIMD before further ARM32,
using one capability claim under ADR-112.

F4j is complete under ADR-125: [ARM32 packet memory and exclusive updates](arm32-memory-unit/CHECKPOINT.md).
AArch64 has 175/175 native handler routes; ARM32 has 77/92. Remaining forms and handler limits are recorded in the current MAP.
