# Module-based Rust migration

Current checkpoint: Complete ARM instruction-form compatibility is delivered
under ADR-143. The [checkpoint](arm-instruction-forms-unit/CHECKPOINT.md),
[reviewed manifest](arm-instruction-forms-integration/form-manifest.json) and
[validation](arm-instruction-forms-integration/validation.json) contain 33,278
exact new cases, 346,766 retained cases, 14/14 gate, four shadow modes,
24 affected gates, eight backend combinations, 1,368 workspace tests and
Debug/Release builds. Independent native/Rust replay totals 380,044 cases
across 88 adapters. The full bridge corpus measures 1.566x. Coverage is for
the pinned native 175 AArch64 and 92 ARM32/Thumb dispatch routes and their
defined forms, with explicit unreachable/error dispositions; it adds no
broader ARM ISA or platform promise. No next module is claimed.

Previous checkpoint: The complete LLVM conversion and simplification module
is delivered under ADR-142, including direct converters/state, native O3,
stream/expression exports and ARM Context callers. [Checkpoint](llvm-unit/CHECKPOINT.md)
and [validation](llvm-integration/validation.json) contain 1,481 exact new
cases, 345,285 retained cases, eight feature combinations, 14/14 gate,
eight affected gates, 1,363 workspace tests and Debug/Release builds.
The final native/Rust replay totals 346,766 across 87 adapters; the full
corpus bridge benchmark is 2.246x. LLVM remains a pinned native dependency.
Whole-library migration remains open; no next module is claimed.
Continue with complete modules.

Active workflow: [ADR-137](DECISIONS.md#adr-137-port-complete-modules-as-large-migration-units),
accepted 2026-11-26, extends
[ADR-112](DECISIONS.md#adr-112-deliver-capabilities-and-test-by-impact).
Complete modules now govern migration boundaries; ADR-112's test-impact
cadence remains. These rules supersede historical per-API and smaller
capability checkpoints in MAP, HANDOFF and the older semantics plans.

F1 is complete under ADR-113:
[AArch64 integer data-flow blocks](aarch64-dataflow-unit/CHECKPOINT.md).
F2 is complete under ADR-114:
[AArch64 conditional execution paths](aarch64-controlflow-unit/CHECKPOINT.md).
F3 is complete under ADR-115: [ARM32/Thumb programs](arm32-execution-unit/CHECKPOINT.md).
F4a is complete under ADR-116: [AArch64 bit manipulation programs](aarch64-bitops-unit/CHECKPOINT.md).
F4b is complete under ADR-117: [AArch64 arithmetic programs](aarch64-arithmetic-unit/CHECKPOINT.md).
F4c is complete under ADR-118: [AArch64 conditional selection programs](aarch64-select-unit/CHECKPOINT.md).
F4d is complete under ADR-119: [AArch64 conditional comparison programs](aarch64-comparison-unit/CHECKPOINT.md).
F4e is complete under ADR-120: [ARM32/Thumb integer programs](arm32-integer-unit/CHECKPOINT.md).
F4f is complete under ADR-121: [ARM field parsing and packing programs](arm-field-unit/CHECKPOINT.md).
F4g is complete under ADR-122: [AArch64 memory programs](aarch64-memory-unit/CHECKPOINT.md).
F4h is complete under ADR-123: [AArch64 system and authenticated control programs](aarch64-system-unit/CHECKPOINT.md).
F4i is complete under ADR-124: [Native AArch64 SIMD programs](aarch64-simd-unit/CHECKPOINT.md).
Use MAP for the current claim and implementation state. The historical F1-F4
breakdown below records delivered work; future units follow whole-module
inventory rather than continuing its small family-by-family schedule.


Historical ADR-124 state: F4i delivers the remaining native AArch64 SIMD
handlers and recorded shared vector forms. All 175 native-dispatched AArch64
IDs have Rust routes, with finite decoded-form coverage and explicit source
limits. Inventory remaining ARM32/Thumb work within its complete source module.

## Delivery boundary

One migration unit is a complete source module: its related public APIs,
internal functions, shared state, callers and required integration move
together. Determine the boundary from the original class/module and its
dependencies, including multiple tightly coupled files when necessary.
A single overload, helper, instruction family or newly usable scenario is
an internal step when it leaves that module's accepted contract unfinished.

Inventory the whole module before editing: native entry points and errors,
existing Rust implementations, missing behavior, state ownership and callers.
The completion checklist must cover every in-scope entry point and shared
behavior, with explicit reasons for exclusions under existing scope decisions.
One successful workload alone does not establish module completion.

Individual functions remain debugging boundaries inside the module. They
do not each need a separate plan, adapter, crate, approval, delivery checkpoint
or full regression run. Continue through internal steps within an authorized
module. Prefer the existing binding-free production cores and a module-level
characterization adapter; reuse existing adapters and recordings. Add a
production crate only for a real dependency or packaging boundary. Existing
small verification crates need not be merged to change the delivery cadence.

At the start of a module, record in MAP:

- The complete module boundary, source files/classes and contract inventory,
  plus executable acceptance scenarios with inputs, outputs, supported
  instruction forms and explicit limits.
- The related APIs, implementation dependencies and shared state that must
  move together. Internal steps stay within this claim.
- A test-impact list: changed code, callers, existing corpora/tests to run,
  cross-architecture consumers and the reason each is affected.
- One module integration milestone, its full regression checks and the
  evidence required to mark every in-scope contract item complete.

Use existing source research, recordings and tools. Fill actual coverage
gaps before changing the corresponding behavior; a new planning-only
checkpoint and another exhaustive matrix are not the default. Characterize
the pinned original and preserve its recordings as ground truth. The tool's
Python adapter units are verification seams, not the delivery schedule for
the underlying C++ library.

## Validation cadence

| Stage | Required work | Completion meaning |
| --- | --- | --- |
| Development | Run the failing case or focused test while debugging, then all affected Rust tests and recorded differential cases before integrating the change. Include callers and consumers of changed shared code. | An internal step works; the module remains in progress. |
| Module integration milestone | Complete the module contract checklist. Run every corpus for the module and affected retained units, their gates, workspace fmt/check/Clippy/tests and debug/release builds, then all retained differential corpora and relevant shadow/integration checks. Refresh the measured port map and benchmark the module with the bridge included. | A complete module can be delivered when every required check passes. |
| Failure or uncertain impact | Expand tests to the dependency boundary implicated by the failure. Changes to shared AST/numeric/CPU/callback behavior can affect both architectures and require broader checks immediately. | Resolve the uncertainty before relying on a focused result. |

Full regression belongs at a module integration milestone, before its
delivery, and sooner when shared changes make test impact uncertain. It is
not repeated after each API edit. Do not use a narrow test selection to
avoid a known failure. A change after final validation invalidates the
affected results and needs revalidation before delivery.

For the existing NOP/common-IR implementation, these are runnable examples
of focused checks, selected only when their implementation is affected:

```powershell
cargo test --locked --offline -p ferriton-arm-context-core --test ir_nop
cargo test --locked --offline -p ferriton-ast-foundation-core --test effect_retention
```

Other existing Context suites include `instruction_read`,
`instruction_expression`, `instruction_memory_write`, `simplification`,
`operand_ast`, `lea`, `disassembly` and the block/memory disassembly tests.
Select them from the actual dependency changes. New execution behavior
also needs its own native differential cases and public Rust integration
tests; passing existing NOP tests cannot establish that behavior.

The workspace portion of a milestone uses the established commands:

```powershell
cargo fmt --all -- --check
cargo check --workspace --all-targets --locked --offline
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo test --workspace --locked --offline
cargo build --workspace --locked --offline
cargo build --workspace --release --locked --offline
```

Use rust-anything `build` and `diff` for affected verification units during
development. At module delivery, complete `build`, `diff`, `bench`, `shadow`
and `gate` for every new or changed verification unit; a delivered port must
pass gate with every recorded case matched. Run the retained-corpus checks
through a current milestone verifier. Historical `verify.py` scripts
contain frozen file/count/preservation assertions: preserve them as
historical evidence and reuse their runners where suitable, rather than
rewrite or reseal their receipts to claim they validate new work.

ADR-112 was a workflow-only change; ADR-111's results were its historical
baseline. F1's current evidence is in its checkpoint and validation receipt;
adapter, case and test totals are measured at each module milestone.

## Historical capability sequence

The following records the earlier capability delivery order within the
accepted ARM execution scope. It is historical under ADR-137, not a schedule
for more small units. Source inventory must settle the next complete module's
remaining contract and exact instruction/form coverage before implementation.

| Unit | APIs and behavior delivered together | Usable acceptance scenario |
| --- | --- | --- |
| F1: AArch64 integer data-flow blocks — complete, ADR-113 | Shared dispatch/common IR; instruction/BasicBlock and scoped processing/prepared semantics; NOP, MOV families, ADD/SUB and flag aliases, LDR/STR through existing symbolic/taint/mode/LEA/callback services. | [Verified binding-free workloads](arm-context-core/tests/aarch64_dataflow.rs) load, compute and store with native-equivalent state and failure order. [Checkpoint](aarch64-dataflow-unit/CHECKPOINT.md): 5,206 exact new cases and the full retained regression. |
| F2: AArch64 conditional execution paths ? complete, ADR-114 | Conditional/unconditional branches and calls/returns with the required comparison/test operations, PC effects, path constraints and taint; integrate them with F1's entry points. | Drive a bounded multi-block program from the public Rust API, exercise both concrete branch outcomes and symbolic conditions, and compare paths, return state and partial failures. |
| F3: ARM32/Thumb program execution — complete, ADR-115 | Reuse the shared execution APIs for coherent data-flow and control-flow programs; include condition codes, IT state, PC rules, interworking and the required load/store/arithmetic handlers. | Execute equivalent ARM and Thumb programs across a mode transition, with native-equivalent concrete/symbolic state, taint, callback ordering and failure behavior. |
| F4: Remaining ARM execution coverage | Group remaining native handlers by complete program workloads and shared dependencies, with the same entry points and characterization seam. | Run representative programs for each added instruction family, retaining the previous capability workloads as integration regressions. |

F1's first acceptance workload is a straight-line block such as
`LDR; ADD; STR; NOP`, plus a flag-setting arithmetic block and a
constant-building block. Test both concrete and symbolized/tainted inputs.
Cover native W/X register rules, alias decoding, shifts/extensions,
addressing/writeback, flag updates and failure order for the forms included
in its declared domain. Source dispatch uses ADD/SUB handlers for their
flag-setting forms; plan by native handlers and decoded metadata rather
than assuming every assembly mnemonic is a distinct handler.

Native entry-point evidence is in
`oracle-native/triton-pinned/src/libtriton/context/context.cpp:602-627`;
the AArch64 dispatch is in
`oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp`.
Existing Rust NOP/common-IR behavior is in `arm-context-core/src/lib.rs`.
These are the starting sources for F1, not proof of the future Rust port.

Do not deliver separate NOP-scoped, NOP-block, HINT-only or one-overload
checkpoints before F1. Include necessary wrappers, helpers and callbacks
inside the capability. Preserve the accepted NOP API for its existing
callers while sharing the execution implementation. Any general entry
point must distinguish unported instructions from native faults and state
its supported domain; a migration gap must never silently succeed.

Resolve required cross-API borrowing/reentry rules within the capability
instead of indefinitely deferring necessary behavior. A genuinely new
compatibility decision needs user input; routine implementation choices
and internal steps within an authorized module do not need renewed
approval. This workflow request does not approve new error semantics,
behavior differences, source activation, solver/LLVM inclusion or release
targets. Those remain governed by the existing decisions.

## Delivery receipt

At each module milestone, report the source module and completed contract
inventory, usable scenarios and public API,
changed files, supported instruction/forms and remaining limits, focused
and full regression results with revisions/counts, gate/diff/shadow results
and measured benchmark scope. Mark the unit done only after these checks
pass. Cite prior evidence as historical when it was not rerun. Keep a
single current module claim and concise handoff; report completed modules
and remaining module contracts as migration progress. Adapter, API and
individual workload counts are supporting evidence.

F4j is complete under ADR-125: [ARM32 packet memory and exclusive updates](arm32-memory-unit/CHECKPOINT.md).
AArch64 has 175/175 native handler routes; ARM32 has 77/92. Remaining forms and handler limits are recorded in the current MAP.
