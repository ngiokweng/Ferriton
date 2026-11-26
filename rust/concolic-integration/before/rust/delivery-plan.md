# Capability-based Rust migration

Current checkpoint: solver-free ARM block simplification under ADR-128,
including snapshots, donor callbacks, address liveness, padding and public
callers; see [checkpoint](block-simplification-unit/CHECKPOINT.md).
All 1,748 new cases and 298,256 total final Rust replay cases match; gate,
16 affected gates and the 1,223-test workspace milestone pass.
Native ARM routing remains complete within ADR-126's finite forms and source
limits. Whole-library migration remains open; continue with capability-sized units.

Active workflow: [ADR-112](DECISIONS.md#adr-112-deliver-capabilities-and-test-by-impact),
accepted 2026-11-25. This governs future work over the historical per-API
checkpoint instructions in MAP, HANDOFF and the older semantics plans.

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
Other F4 families remain open. Use MAP for the current claim and implementation state.


Historical ADR-124 state: F4i delivers the remaining native AArch64 SIMD
handlers and recorded shared vector forms. All 175 native-dispatched AArch64
IDs have Rust routes, with finite decoded-form coverage and explicit source
limits. Keep capability-sized units when inventorying remaining ARM32/Thumb work.

## Delivery boundary

One migration unit is a usable capability: related APIs, their callers,
shared state and the integration needed to run a real scenario together.
Individual functions remain useful debugging boundaries inside that unit.
They do not each need a separate plan, adapter, crate, approval or full
regression run. Prefer the existing binding-free production cores and one
capability-level characterization adapter; add a production crate only for
a real dependency or packaging boundary.

At the start of a unit, record in MAP:

- The capability and an executable acceptance scenario, including inputs,
  outputs, supported instruction forms and explicit limits.
- The related APIs, implementation dependencies and shared state that must
  move together. Internal steps stay within this claim.
- A test-impact list: changed code, callers, existing corpora/tests to run,
  cross-architecture consumers and the reason each is affected.
- The integration milestone, its full regression checks and the evidence
  required to call the capability complete.

Use existing source research, recordings and tools. Fill actual coverage
gaps before changing the corresponding behavior; a new planning-only
checkpoint and another exhaustive matrix are not the default. Characterize
the pinned original and preserve its recordings as ground truth. The tool's
Python adapter units are verification seams, not the delivery schedule for
the underlying C++ library.

## Validation cadence

| Stage | Required work | Completion meaning |
| --- | --- | --- |
| Development | Run the failing case or focused test while debugging, then all affected Rust tests and recorded differential cases before integrating the change. Include callers and consumers of changed shared code. | An internal step works; the capability remains in progress. |
| Capability integration milestone | Run every corpus for the capability and affected retained units, their gates, workspace fmt/check/Clippy/tests and debug/release builds, then all retained differential corpora and relevant shadow/integration checks. Refresh the measured port map and benchmark the capability with the bridge included. | A complete capability can be delivered when every required check passes. |
| Failure or uncertain impact | Expand tests to the dependency boundary implicated by the failure. Changes to shared AST/numeric/CPU/callback behavior can affect both architectures and require broader checks immediately. | Resolve the uncertainty before relying on a focused result. |

Full regression belongs at a capability integration milestone, before its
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

For every new or changed verification unit, use rust-anything
`build`, `diff`, `bench`, `shadow` and `gate`; a delivered port must pass
gate with every recorded case matched. Run the retained-corpus checks
through a current milestone verifier. Historical `verify.py` scripts
contain frozen file/count/preservation assertions: preserve them as
historical evidence and reuse their runners where suitable, rather than
rewrite or reseal their receipts to claim they validate new work.

ADR-112 was a workflow-only change; ADR-111's results were its historical
baseline. F1's current evidence is in its checkpoint and validation receipt;
adapter, case and test totals are measured at each capability milestone.

## Next capability sequence

The following is the capability delivery order within the accepted ARM
execution scope, replacing the former API-by-API breakdown. F1 and F2 are complete;
F3 and F4a are complete; other F4 families remain open. Source inventory at each capability's start must
settle its exact instruction/form coverage.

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
and internal steps within an authorized capability do not need renewed
approval. This workflow request does not approve new error semantics,
behavior differences, source activation, solver/LLVM inclusion or release
targets. Those remain governed by the existing decisions.

## Delivery receipt

At each capability milestone, report the usable scenario and public API,
changed files, supported instruction/forms and remaining limits, focused
and full regression results with revisions/counts, gate/diff/shadow results
and measured benchmark scope. Mark the unit done only after these checks
pass. Cite prior evidence as historical when it was not rerun. Keep a
single current claim and concise handoff; count completed capabilities,
not adapter or API count, as migration progress.

F4j is complete under ADR-125: [ARM32 packet memory and exclusive updates](arm32-memory-unit/CHECKPOINT.md).
AArch64 has 175/175 native handler routes; ARM32 has 77/92. Remaining forms and handler limits are recorded in the current MAP.
