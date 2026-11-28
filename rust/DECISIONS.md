# Decisions

## ADR-147: Continue the remaining delivery and acceptance audit

Status: local integration complete; external platform runs pending (2026-11-28).

The user requested the remaining work in `MIGRATION_AUDIT.md`. R01–R13 have
completed milestones; continue R14 platform/CI delivery and R15 contract and
ledger consolidation as complete modules under the existing Rust SDK scope.
The [plan](migration-audit-r14-r15-plan.md) defines current-source checks and
preserves historical evidence without rewriting its meaning.

Prepare Windows/Linux/macOS CI, fix platform-specific build assumptions, test
actual optional-backend execution in an isolated installed SDK, and maintain a
source-header/capability inventory with evidence, exclusions and honest counts.
Only executed runners are validated platforms. A configured CI job does not
establish Linux/macOS acceptance, and public declaration counts do not prove
equivalence of every C++ API or every legal input. Original-language bindings,
x86/RISC-V, crates.io publication and remote release remain outside this scope.

The [source-bound local acceptance](migration-audit-r14-r15/validation.json)
passes 1,448 workspace tests, eight backend combinations, 16 public Solver tests,
1,481 unchanged LLVM cases, twelve build-script branch checks, five contract
validator regressions and default/all-backend isolated SDK installations.
All 4,914 retained evidence files/checksums are unchanged. The LLVM strict gate's
caught-error false negative is retained separately; native execution traces of
both explicit raise sites support the reviewed accounting result, with every
other check intact. No full native LLVM corpus or new performance measurement
is claimed. R14 Linux/macOS execution and clean Windows/macOS native SDK
deployment remain explicit follow-up work; R15's maintained contract/ledger and
acceptance entry point are delivered. The local claim is closed.

## ADR-146: Complete R11–R13 with a Rust SDK and measured performance acceptance

Status: complete (2026-11-28).

The user authorized audit R11–R13, selected a unified Rust package and relocatable
source SDK for R13, and then explicitly chose continued optimization of both
remaining slow workloads. The unchanged complete corpora now all meet native
speed: libc execution is 1.041x and AST-lowlevel is 1.361x in the final bridge
suite. The complete source-bound integration receipt passed with 1,448 workspace
tests, eight facade backend configurations, eleven affected gates, and the
rebuilt isolated SDK.

Deliver the original image/catalog unchanged and prove real execution of all
79 symbols with initialized callers. Preserve the core type identities through
`ferriton`, version internal dependencies and export physically self-contained
production packages/assets/Capstone. Validate an extracted installation outside
the checkout, including optional backend source resolution. crates.io publication
and original Python/C++ replacement APIs are not part of the selected Rust SDK.

Optimize without changing corpus, expected results, tolerance, test floors or
observation work. Use focused proof during internal steps and one complete
integration milestone after both residual workloads meet the selected standard.
Rebuild and revalidate the source SDK after production changes. All prior
source pins, exact recordings, raw strict gate failures and source-aware review
proofs remain historical evidence. R14/R15 remain separate.


## ADR-145: Close migration audit R04–R10 with explicit ownership contracts

Status: complete (2026-11-27).

Context: The user invoked rust-anything to continue R4–R10, then accepted
the additive byte API design and allowed interface changes. R05 was already
complete under ADR-143. The complete-module rules authorize related APIs,
shared state, callers and native evidence together.

Decision: Expose low-level AST graph operations; align the actual Capstone
source to 5.0.7 while keeping binding versions; characterize exceptional
callback exits and populated mixed-architecture engine assignment; provide
native-slot BasicBlock editing and local-address effect ordering; and retain
arbitrary metadata bytes through storage, copying, hashing, lookup, converters,
callback allocation and byte output APIs. Existing UTF-8 APIs remain available.
Borrowed text views replace invalid UTF-8, while fallible String renderers
report it explicitly and byte renderers preserve the original stream.

Native callback capture destruction during an active invocation, raw donor
lifetimes and leaked displaced engines differ from the established safe Rust
ownership policies. Keep those differences visible and tested. Source-proven
invalidated iterators, suspended deleted-engine methods and uninitialized
copied Thumb fields are not targets for reproducing undefined behavior.
Raw Rust Vec operations and cross-process allocator pointer sequences retain
their documented boundaries; new typed operations cover defined slot rules.

The source-aware gates account for the fingerprinted C++ implementation behind
short Python observation loaders, using the unchanged 3x+50 budget. Preserve
strict v5 size-only failure receipts alongside their successful checks. No
recording, tolerance, known difference or test floor is weakened. Capstone-sys
0.18.0 intentionally becomes a local dependency containing verified 5.0.7
sources; the original registry checksum remains in historical lock evidence.

Evidence: All 96 adapters pass final target acceptance across 395,820 case
replays: 385,516 retained inputs and 10,304 new cases. The retained native pin
still matches every old recording; 168 previously authorized MOV corrections
are separately resolved against repeated current-native observations. The five
new modules pass 426/1,062/101/531/8,184 exact cases, gates of
12/14/12/14/12 checks and four zero-mismatch shadow modes each. The 20 affected
historical adapters pass 244 gate checks over 38,188 cases.

Complete workspace fmt/check/Clippy, 1,423 tests and Debug/Release builds pass.
All eight LLVM/Z3/Bitwuzla configurations and the enabled public Solver
converter tests pass with matching source pins. The AST low-level fixture is
approximately 32% slower; the other fixture speedups range from 2.938x to
22.385x. These construction/JSON/bridge measurements do not establish
application performance. Historical evidence and dependency preservation pass.

Consequences: Record the completed modules and measured ownership differences
in [audit](MIGRATION_AUDIT.md), [plan](migration-audit-r4-r10-plan.md) and the
source-bound [integration acceptance](migration-audit-r4-r10/validation.json).
R11–R15, other release platforms and whole-library cutover remain separate.
No source activation or original-language fallback is introduced.

## ADR-144: Close migration audit modules R01–R03

Status: complete (2026-11-27).

Context: The user invoked rust-anything and authorized R1–R3 from
[MIGRATION_AUDIT.md](MIGRATION_AUDIT.md). The existing module-level rules
authorize related APIs, state and callers together; no per-function approval
or source-language activation is needed.

Decision: Implement the current-sibling AArch64 MOV lane/taint correction,
complete persistent DOT lifting and all three public SMT converters in the
existing binding-free cores. Add three isolated characterization adapters.
Keep the original pinned native build, recorded expectations, generated old
bindings and dependency versions intact. R01 uses a separately sealed current
Triton oracle; R02/R03 use direct native C++ observers over retained libraries.

DOT identity comparison maps allocation IDs independently and compares whole
graph records while preserving sharing, synthetic variable counters, labels,
styles and multiline metadata order. Metadata conflicts for expressions sharing
one root reproduce the retained Windows MSVC map's FNV/bucket/growth order;
39 independent compiled STL probes support that behavior. Safe ownership retains
old graph handles. The vector order helper has quadratic cost for large slices.

Public SMT converters return composable native backend objects, preserve
evaluation defaults, inventories and failure state, and reuse existing Solver
conversion code. The safe Z3 binding's thread-local context remains the backend
owner. One isolated, documented FFI call selects native C++ printing because
the maintained binding has no safe setter; all other solver code denies unsafe.

Local proofs match 3,375 MOV, 1,139 DOT and 958 SMT cases. MOV/DOT strict gates
pass 14/14 each; SMT's audited source-aware gate passes 12/12 against the actual
C++ sources. Its strict initial gate's 13 successful checks and size-only
Python-wrapper denominator failure are archived. Four shadow modes per module
have zero mismatches. No expected result, tolerance or known-difference waiver
is introduced. Scenario benchmarks are 5.531x/2.188x/9.675x respectively; bridge,
construction and context/warmup costs preclude application-speed claims.

The [joint acceptance](migration-audit-r1-r3/validation.json) validates 385,516
unique inputs across 91 adapters: 379,876 unchanged historical expectations,
168 independently re-recorded current-native MOV results and 5,472 new cases.
All 380,044 old inputs still match their original native pin. Original recordings
and false historical replay receipts remain intact. Every changed input is
restricted to the three exact MOV opcodes and matches repeated current-native
observations plus rebuilt Rust. Ten affected gates pass unchanged; the ARM-form
gate retains its six old MOV expectation failures and 13 successful quality
checks, with those six results resolved by the separate current-native proof.

The complete 1,388-test workspace baseline passes. The final DOT-only delta
passes 70 AST, six public DOT and two transport tests, plus final complete
fmt/check/Clippy and Debug/Release builds. Eight backend feature combinations
and seven public SMT consumers pass. Preservation checks cover 9,894 historical
files and all old dependency versions/checksums.

Consequences: Close R01–R03 within the stated Windows x64 MSVC contracts.
See [plan](migration-audit-r1-r3-plan.md),
[MOV checkpoint](aarch64-mov-lanes-unit/CHECKPOINT.md),
[DOT checkpoint](dot-unit/CHECKPOINT.md),
[SMT checkpoint](smt-converter-unit/CHECKPOINT.md) and
[joint verifier](migration-audit-r1-r3/verify.py). R04 and R06–R15,
other platforms and whole-library migration remain open.

## ADR-142: Port the complete LLVM conversion and simplification module

Status: complete (2026-11-27); claim `codex-llvm-2026-11-27` closed.

The user approved the [complete module plan](llvm-plan.md). Both direct
converters, persistent state, lifter, O3, nullable reverse results and
owner/scoped ARM Context integration are delivered together under ADR-137.
The optional default-off feature uses matching LLVM 20.1.8 and Inkwell
0.11.0. Rust links dynamic LLVM-C to avoid mixing the SDK static MT CRT
with Rust; the isolated enabled reference uses MT static libraries.
[Implementation/build contracts](research/llvm-implementation.md) record
this resolved build choice and the native-defined compatibility boundary.

[Checkpoint](llvm-unit/CHECKPOINT.md) and [validation](llvm-integration/validation.json):
1,481 exact new cases, 282 direct API scenarios, three enabled original tests,
three ARM programs, 14/14 gate, four clean shadows, eight affected gates and
eight backend feature configurations pass. Workspace fmt/check/Clippy,
1,363 tests and Debug/Release builds pass. All 345,285 retained cases match;
the complete native/Rust replay is 346,766 across 87 adapters. Existing
sources, recordings, receipts and dependency pins remain intact. The full
bridge corpus measures 404.044 microseconds native versus 179.918 microseconds
Rust per call (2.246x); this is not an application-speed claim. No source
activation, known difference, tolerance or original fallback is introduced.
The module is complete; no next module is claimed.

Active migration cadence:
[ADR-137](#adr-137-port-complete-modules-as-large-migration-units) and
[delivery-plan.md](delivery-plan.md), retaining ADR-112's test-impact cadence.
Earlier per-API and smaller capability checkpoints are historical where
superseded by ADR-137; behavior contracts still apply.

Latest completed module: [LLVM / ADR-142](llvm-unit/CHECKPOINT.md).

## ADR-001: Rust library and architecture scope

Status: accepted (2026-11-20)

Context: The target is a Rust rewrite of Triton's architecture-specific implementation. The first unit is AArch64 CPU/register/disassembly; porting proceeds one unit at a time.

Decision: Deliver a Rust library covering ARM32 and AArch64. Exclude x86 and RISC-V. Require exact observable behavior, including register metadata, memory rules, disassembly output, and error behavior.

Consequences: Use the pinned Triton source build as the oracle and preserve source quirks. Differential coverage can demonstrate tested cases but cannot by itself prove equality for all possible inputs. Stop at the AArch64 checkpoint before starting ARM32.

## ADR-002: Continue with the ARM32 CPU unit

Status: accepted (2026-11-21)

Context: AArch64 reached its checkpoint with gate passing. The user requested continuing with rust-anything.

Decision: Port the next mapped unit: ARM32 concrete CPU, register metadata, and ARM/Thumb disassembly. Reuse the pinned source oracle and Capstone binding; characterize Thumb IT state and PC mode selection explicitly. Keep instruction execution semantics for the following checkpoint.

Consequences: Deliver a separate `ferriton-arm32` crate and record observable errors exactly. Stop after this unit passes gate, reporting measured performance and remaining scope.

## ADR-003: Continue with shared ARM operand properties

Status: accepted (2026-11-21)

Context: The user requested continuing with rust-anything after the ARM32 checkpoint. Source inspection shows both instruction-semantics classes require symbolic and taint engines, which ADR-001 excludes. The remaining shared `ArmOperandProperties` class is independent of those engines and is used by both CPU/disassembler implementations.

Decision: Take that common architecture class as the next bounded unit. Deliver `ferriton-arm-operands`, preserving constructor, copy/assignment, getters, setters, enum IDs, errors, and state changes before exceptions. A native Python extension calls the pinned C++ implementation because the existing Python bindings do not expose its setters. No symbolic or taint implementation is added.

Consequences: Characterize all enum values and extension-size error paths, gate this unit, then stop at its checkpoint. Full instruction execution remains open and needs an explicit scope decision about its engine dependencies. CPU decoders can adopt the shared type in a later separately verified change.

## ADR-004: Integrate shared properties into both CPU decoders

Status: accepted (2026-11-21)

Context: The user requested continuing with rust-anything after the shared-property checkpoint. The next bounded unit in the handoff is adoption of that verified value type by the existing AArch64 and ARM32 decoder conversions.

Decision: Reuse `ArmOperandProperties` for decoded register, immediate and memory-index properties. Retain the existing public JSON shape and exact original behavior, including extension errors, VAS register names, ARM32 RRX=1, independent register/immediate shifts and subtraction. Keep the original recordings intact; verify both CPU crates and the shared crate at this checkpoint.

Consequences: Remove duplicate property calculations rather than add instruction execution. Benchmark the verification adapters, regenerate shadows, and stop after the integration passes gate. Instruction semantics still require a separate scope decision about the excluded symbolic/taint/AST dependencies.

Integration detail: Directly depending on the shared verification crate made MSVC reject duplicate `PyInit__native` symbols from the generated Python bridges. `ferriton-arm-operands-core` therefore supplies a plain Rust library target whose source is the existing `arm-operands-unit/src/port.rs`. Both decoders use that target. There is one implementation file, no copied property logic, and no changes to generated bindings. The existing unit crate continues to run that file's tests and provide its characterization bridge.

## ADR-005: Expand the ARM execution dependency scope

Status: accepted for scope and dependency planning (2026-11-21); implementation plan and first unit subsequently approved in ADR-006.

Context: After the decoder integration checkpoint, the user chose option 1: preserve Triton's ARM execution semantics by expanding scope to its required engine dependencies, and requested continuing. NOP itself creates a symbolic PC expression and changes taint; a concrete-only interpreter does not preserve the accepted behavior. Source inspection also finds AST/expression and architecture/callback data cycles.

Decision: Include the AST, symbolic, taint, path, modes and shared architecture/IR dependencies required for faithful ARM32/AArch64 execution. This resolves the earlier engine-scope exclusion recorded in ADR-003/ADR-004 and the prior handoff. Retain the Rust library target, pinned original, exact observable-behavior requirement, and exclusion of x86/RISC-V execution. Produce a source-derived dependency plan before claiming the next implementation unit. The concrete proposal is [semantics-plan.md](semantics-plan.md), starting with the independent native SymbolicVariable metadata type; its approval is separate from the accepted scope choice.

Consequences: The existing three CPU/property units remain completed only for their documented scope. AST and SymbolicExpression reference data must be designed together, with AST-bearing operand/instruction and callback contracts accounted for. Do not silently replace missing engine behavior with a concrete-only implementation or a generic solver AST. Z3/Bitwuzla/LLVM services are optional source-build capabilities, not execution prerequisites; their inclusion, backend and solver-capable oracle remain separate decisions before any such unit starts. Existing verification results and recordings are retained; this planning checkpoint introduces no newly gated Rust implementation.

## ADR-006: Implement SymbolicVariable as the first semantics dependency

Status: accepted (2026-11-21).

Context: The user approved the concrete semantics migration plan and its first SymbolicVariable unit. The native class is independent of AST/CPU/solver state; the existing Python factory cannot independently exercise native constructor IDs/origins or copy operations.

Decision: Port the native metadata class, including explicit kind/origin/id/size/alias construction, copy/assignment, seven getters, alias/comment setters, stream formatting and ID-only less-than. Use a native characterization helper linked to the pinned original, a thin Python adapter, and a generated PyO3 verification bridge. Keep engine factory ID allocation and ownership outside this unit. Preserve full UTF-8 strings, including embedded NUL, via length-aware native transport. Require a passing gate, full recorded diff, benchmark and shadow checks before completing the checkpoint.

Consequences: Production metadata behavior uses Rust standard-library types; serde_json/PyO3 are characterization transport. Native enum fixtures use only the three declared kinds. Fixed-width metadata bounds are checked by the adapter to avoid undefined casts. Keep the original three recordings unchanged. Stop after this unit's checkpoint; Modes is the next proposed unit and needs its own go-ahead.

Implementation checkpoint: [SymbolicVariable](symbolic-variable-unit/README.md) passes gate 12/12 and 2,392/2,392 recorded cases; workspace tests pass 34/34. The temporary scenario parser uses Python stdlib JSON through existing PyO3 to preserve the adapter's parsing behavior; no original adapter/helper is imported by Rust. Metadata methods remain std-only. The UTF-8 text domain includes NUL; arbitrary invalid-UTF8 native bytes, literal Python surrogate requests and pathological JSON-recursion error parity are documented transport limits. No generated bindings, prior recordings, native original source, known-difference exceptions or float tolerances were changed.

## ADR-007: Continue with native Modes

Status: accepted (2026-11-21).

Context: The user requested continuing with rust-anything after the SymbolicVariable checkpoint. Modes is the next bounded unit in the approved semantics plan (wave 0b).

Decision: Port the 12 declared mode IDs, constructor defaults, queries, enable/disable, clear and independent copy/assignment. Preserve PC_TRACKING_SYMBOLIC enabled on construction and disabled after clear. Record the native class through a fingerprinted helper and thin adapter, including all 4,096 declared-mode subsets; gate, benchmark and shadow this unit separately. Use std-only Rust behavior and existing PyO3/JSON verification transport.

Consequences: Invalid or undeclared enum casts are outside the typed native API; reject them at the adapter boundary. Observations query IDs in declared order, exposing no unordered-set iteration order. Modes only stores flags; mode-dependent AST/engine effects stay in later units. Stop at its completed checkpoint before numeric/shared architecture contracts.

Implementation checkpoint: [Modes](modes-unit/README.md) passes gate 12/12 and 4,707/4,707 recorded cases, covering all 4,096 flag subsets and 62,751 native operations. Four unit tests and all 38 workspace tests pass, as do locked clippy, formatting and locked release build. Full-corpus shadow reports no mismatches in every mode. The verification benchmark is 28,102.52 ns original versus 14,370.36 ns Rust (1.96x); it includes JSON/native transport and does not establish a raw mode-operation speedup. All four prior corpora and 17 prior implementation/configuration hashes are unchanged; all 21 tracked original-source hashes match. The temporary parser uses Python stdlib JSON through existing PyO3; native mode methods use std only. No generated bindings, original source, known differences or tolerances changed.

## ADR-008: Continue with the width-aware numeric value contract

Status: accepted (2026-11-21).

Context: The user requested continuing with rust-anything after the Modes checkpoint. Wave 1 of the approved plan calls for numeric and shared CPU/architecture contracts before the coupled AST core. Existing research identifies num-bigint/num-traits as partial-fit dependencies already in the workspace.

Decision: Take the numeric value portion as one bounded unit: 1..512-bit constants, wrapping add/subtract/multiply, negation, bitwise operations, unsigned/signed division and remainders, signed modulo, and the three shifts. Characterize the pinned native AST constant evaluator through a thin Python adapter, observing only numeric value, width and errors. Implement a native Rust BitVector value type using the existing arithmetic crates. Preserve low-u32 shift counts, defined division by zero and fixed-512-bit signed intermediates. Record every width, boundary/sign combinations and seeded inputs before porting.

Consequences: This unit does not implement graph nodes, hash/depth, representation, mutation, references, mode-dependent rotations, extensions, comparisons or instruction execution. The shared CPU/operand/instruction/callback contract is documented alongside it and remains a later checkpoint. Keep all five prior corpora and implementations intact. Require build, exact diff, benchmark, full-corpus shadow and gate; stop after this unit.

Implementation checkpoint: [Numeric values](numeric-unit/README.md) passes gate 12/12 and 3,409/3,409 cases, observing 68,882 native operations across all 512 widths. Eighteen original numeric test methods contributed 1,736 captured calls (687 distinct requests). Five Rust unit tests and all 43 workspace tests pass; locked clippy, formatting, locked release build and all shadow modes pass. The verification benchmark is 246,180 ns original versus 37,393 ns Rust (6.58x), including original AST construction and JSON/Python transport. Preserve native OR mismatched-width/unmasked-result behavior and signed modulo fixed-512 intermediate overflow. All five prior corpora and implementation/configuration baseline hashes remain intact; the original is clean with 29 tracked source fingerprints matching. [The contract design](research/numeric-and-architecture-contracts.md) specifies the next plain CPU library integration. No graph/CPU integration completion, known difference or float tolerance is implied.

## ADR-009: Expose both verified CPUs as plain Rust libraries

Status: accepted (2026-11-21).

Context: The user requested continuing with rust-anything after the numeric checkpoint. The approved handoff specifies plain CPU targets before shared architecture types. Depending on both verification crates links duplicate generated `PyInit__native` entry points.

Decision: Add `ferriton-aarch64-core` and `ferriton-arm32-core` library targets pointing directly at their existing verified `src/port.rs` files, following `ferriton-arm-operands-core`. Keep the generated bindings and implementations intact. Link both targets in a single Rust integration consumer, replay the retained CPU corpora through those targets, and check public state/decoder behavior and ARM32 native fields. Audit that their dependency closure contains no PyO3, Python bridge or original runtime. Re-run both CPU gates and the shared-property gate, locked workspace checks, full-corpus shadows and native ARM32 probes.

Consequences: This checkpoint adds linkable library targets, with distinct existing Register wrappers and JSON disassembly/scenario APIs. Shared register/immediate/range contracts, AST-backed architecture data, callbacks and instruction execution remain subsequent units. No new registry dependency, known difference, tolerance change or recording replacement is needed. Stop after this integration checkpoint.

Implementation checkpoint: [Plain CPU library integration](cpu-integration/README.md) links both core targets in one release consumer without PyO3 or original-runtime dependencies. Five new tests replay both retained CPU corpora (1,003 scenarios), eight native ARM32 cases and public state/decoder interactions. All 48 workspace tests, locked clippy, formatting, release build and the example from an empty directory pass. Both CPU gates and the shared-property gate pass 12/12; diff matches 2,818/2,818 cases and full-corpus shadows report zero mismatches. All six corpora and 61 retained artifact hashes match; the two new local packages are the only lockfile additions. The original remains clean with 29 source hashes matching. Verification benchmarks are 1.70x AArch64, 1.16x ARM32 and 3.17x shared properties; they measure adapter scenarios, not before/after integration speed. No original implementation, generated binding, recording, known difference or tolerance changed. Shared native range/register/immediate contracts are next.

## ADR-010: Continue with shared architecture value types

Status: accepted (2026-11-21).

Context: The user requested continuing after ADR-009. The next bounded unit in the approved handoff is native range/register/immediate characterization.

Decision: Port BitsVector range metadata (distinct from numeric BitVector), explicit Register metadata and Immediate values, including copy/assignment, inherited range/property mutations, native equality/ordering/overlap/formatting, integer size inference and floating encodings. Reuse the verified ARM operand properties and existing num-bigint. Port the original small half-conversion routine faithfully: its truncation/NaN rules differ from a general IEEE rounding helper. A RegisterSource trait represents the native CpuInterface metadata constructor; the verification adapter resolves real ARM CPU metadata through the verified plain targets. Keep CPU Register wrappers intact. Use a fingerprinted native helper, record before porting, then require build/diff/bench/shadow/gate and locked workspace checks.

Consequences: No new registry dependency or tolerance is authorized. Explicit native enum fixtures are ARM IDs or INVALID; invalid cross-architecture lookups are native error cases. AST-backed operands, callbacks, common CPU facade and decoder adoption are later integration. Production value methods must not call Python or the original; JSON/PyO3 remains temporary verification transport. Stop at this unit's completed checkpoint.

Implementation checkpoint: [Shared architecture values](architecture-values-unit/README.md) passes gate 12/12 and 2,049/2,049 cases. There are 1,826 explicit workloads run twice before porting, 22,867 native operations, all 512 range widths, 997 AArch64 and 21 ARM32 specifications, and 2,767 errors covering all 14 native messages. Thirty unchanged original test method bodies contribute 39 captured calls. Five Rust tests and all 53 workspace tests, locked clippy, formatting and release build pass; full-corpus shadow has zero mismatches in every mode. The adapter benchmark is 160,212 ns original versus 102,543 ns Rust (1.56x), including JSON/Python/native transport. All six prior corpora and 64 retained artifact hashes match; the one local package is the only lock addition. The original remains clean, with 39 source/test hashes matching. Value methods are Rust; the package still contains temporary PyO3 verification transport. A binding-free shared target and bounded CPU metadata integration follow; existing CPU wrappers, original source, generated bindings, recordings, known differences and tolerances are unchanged.

## ADR-011: Expose binding-free values and typed CPU metadata

Status: accepted (2026-11-21).

Context: The user requested continuing with rust-anything after ADR-010. The handoff specifies a binding-free value target and real metadata resolution through both CPUs before broader facade/decoder adoption.

Decision: Compile the verified architecture value implementation as `ferriton-architecture-values-core`, with its Python parser and private characterization resolver behind a verification feature enabled only by the existing unit package. Both CPU targets depend on this lower-level library and implement its RegisterSource trait using their source-derived metadata tables. Retain their existing Register wrappers. Verify all native metadata snapshots and errors from the retained value corpus through a Rust consumer, audit the dependency closure, and re-run value/CPU/property gates, locked workspace checks and full-corpus shadows.

Consequences: The dependency direction is operand properties -> shared values -> CPUs, without a crate cycle or new registry dependency. No recording, generated binding, known difference or float tolerance changes. Shared value methods keep their existing implementation. CPU writes, typed decoder output, AST-bearing architecture data and callbacks remain later units. Stop after this integration checkpoint.

Implementation checkpoint: [Binding-free values and typed CPU metadata](value-integration/README.md) passes four gates at 12/12 and 4,867/4,867 retained cases. Both CPUs implement the shared trait; a native consumer checks 1,038 recorded metadata observations, all 1,018 register specifications and both native lookup errors. All 57 workspace tests, locked clippy, formatting, release build and the empty-directory release consumer pass. Full-corpus shadows report zero mismatches across 16 unit/mode checks. All seven corpora and 67 retained artifact hashes match; value methods/verification logic are unchanged after formatting, and CPU changes only add the metadata implementation. No new registry dependency, original modification, generated binding change, recording replacement, known difference or tolerance change. Adapter speedups are 1.76x AArch64, 1.22x ARM32, 2.85x properties and 1.63x values; they do not measure direct metadata-boundary performance. Concrete facade/typed decoder adoption is next.

## ADR-012: Continue with a concrete CPU facade and typed decoded snapshots

Status: completed (2026-11-21).

Context: The user requested continuing after ADR-011. The handoff specifies concrete CPU state operations and bounded typed decoder adoption before AST integration.

Decision: Add a common ARM32/AArch64 facade using RegisterId, u64 addresses and a checked unsigned 512-bit value that never masks writes. Reuse verified CPU implementations and shared Register/Immediate values. Provide typed decoded instruction/operand/address snapshots, retaining vector indices, subtraction and PC-relative metadata without claiming native AST-bearing MemoryAccess or Instruction execution effects. Add a native CPU oracle seam, record state/error/decoder sequences before implementation, then gate the new characterization unit and re-run affected CPU/value/property gates and workspace checks. Preserve all previous corpora and generated bindings. Keep legacy CPU JSON shapes intact.

Consequences: No engine/Context callback API or graph placeholder is added; prior callback behavior stays under existing CPU regression gates. Native exclusive tags and CPU clear/Thumb/IT state are exercised directly. No new registry dependency, known difference or tolerance is authorized. Typed facade methods are production Rust; the native oracle/Python bridge are verification only. Stop after this unit's checkpoint.

Implementation checkpoint: [Concrete CPU facade and typed decoder](concrete-cpu-unit/README.md) passes its 12/12 gate and 2,131/2,131 native-recorded scenarios. Five external consumer tests cover typed values, aliases, failed-write state, memory wrapping/validation, exclusive-tag errors and persistence, Thumb/IT state, and decoder metadata. Four affected unit gates pass 12/12; all 4,949 retained scenarios match. The workspace's 64 tests, locked clippy, formatting, locked release build and empty-directory plain Rust release consumer pass. Full-corpus shadow checks have zero mismatches across old/shadow/new/kill-switch modes; eight native ARM32 probes pass twice each. The direct native oracle records 1,920 scenarios twice (36,286 operations, 25,276 decodes and 6,820 errors) and verifies nine pinned source fingerprints. All 81 prior integration artifacts are either unchanged or documented: 75 match exactly and six have recorded intentional changes. Cargo's registry dependencies remain unchanged.

The plain Rust reads return `BigUint`/`Vec<u8>` values and decoded snapshots preserve vector-index, subtraction and PC-relative fields; old CPU JSON shapes remain intact. The JSON scenario bridge benchmark is 0.278x of the native Python/C++ route across three runs (0.269x to 0.284x), so it remains a verification path and is not wired into performance-sensitive callers. Direct typed-API performance is not measured. No original Triton source, retained recording, known difference or tolerance changed. AST graph ownership and execution remain open for the next separately approved unit.

## ADR-013: AST/expression design evidence and leaf integration proposal

Status: design checkpoint completed (2026-11-21); first leaf integration subsequently approved and completed under ADR-014. Graph implementation remains open.

Context: The user requested continuing with rust-anything after ADR-012. The handoff's next bounded work is AST/expression ownership design. Native source couples AST/context/representations, SymbolicExpression and MemoryAccess through actual strong data references. Existing Numeric/Modes/SymbolicVariable behavior is verified, but their packages still import PyO3 and generated module entry points unconditionally.

Design proposal: [ast-plan.md](ast-plan.md) recommends one binding-free shared model with safe Rc/Weak handles, explicit identity, weak counted parents, short interior borrows and native context retention rules. Preserve committed mutations after errors, skipped cache updates, parent-counter/copy quirks and dead variable names. First expose the three already verified leaf implementations through plain targets and verification-feature separation, then separately approve a bounded graph/reference adapter and implementation. Graph-owned full MemoryAccess origin data closes the type cycle; callback/Context orchestration stays above the model. No placeholder expression, solver substitution, new registry dependency, known difference or float tolerance is proposed. This paragraph records the reviewed proposal, not user approval to implement it.

Evidence: [Design validation](ast-planning/validation.json) passes 10 Python graph scenarios, 16 native assertions and six reused original lifetime tests, twice each with identical results. The native lifetime test runs from a generated copy with exactly six architecture-fixture substitutions to AArch64 because the pinned oracle's Capstone is ARM-only. All 39 retained original-source hashes and 163 retained source/configuration/corpus files match. The original checkout is clean and the eight adapter ports map without stale recordings. Production Rust is unchanged; no new Rust gate/diff/benchmark is claimed and ADR-012 checks are retained historical evidence.

Consequences: The proposed first integration checkpoint must preserve all 10,508 numeric/modes/variable cases, pass their three gates, link a single plain Rust consumer without Python or original-runtime dependencies, and pass locked workspace/consumer/shadow checks. Deep anchors/garbage, mixed contexts, cyclic inputs and raw pointer-dependent iteration order remain explicit graph characterization requirements. AST implementation and ARM execution remain open; solver/LLVM capabilities retain their separate decision boundary. Wait for approval of this concrete next implementation unit as required by rust-anything's plan checkpoint.

## ADR-014: Expose binding-free semantics leaves

Status: accepted and completed (2026-11-21).

Context: The user explicitly approved starting the concrete first integration unit from ADR-013. AST production reuse needs Numeric, Modes and SymbolicVariable without the Python verification packages' generated module entry points.

Decision: Add `ferriton-numeric-core`, `ferriton-modes-core` and `ferriton-symbolic-variable-core`, compiling each existing port file directly. Add verification guards only around imports, transport helpers and existing tests; keep that feature enabled by default in the unit packages. Leave generated bindings, adapters and recordings unchanged. One release consumer links all three plus shared values and both CPU targets; test-only orchestration drives typed APIs without importing any verification package. Modes/variable production dependencies are std-only; numeric uses existing arithmetic crates.

Implementation checkpoint: [Validation](semantics-leaves-integration/validation.json) passes the three 12/12 gates and exact 10,508/10,508 retained cases. All 9,530 valid scenarios replay through the pure targets (142,293 operations, 813 native errors); 978 invalid JSON-transport requests stay in the gate/shadow corpus. Four external consumer tests and all 68 workspace tests pass. No-default-feature core-only tests, locked clippy/formatting/release workspace build, an empty-directory release consumer with Python environment removed, all 12 full-corpus shadow mode checks and the eight-adapter map pass. Dependency audits show no Python/original runtime or verification package in the production or consumer closures. Removing only verification guards recovers each prior port file exactly. All 39 source fingerprints match; of 163 retained artifacts, 155 are exact and eight are documented source/configuration changes. The lockfile adds only the three local packages; registry dependencies remain unchanged.

Measurements: Verification scenario timings are 250,251 ns native vs 42,953 ns Rust for numeric (5.83x), 25,842 vs 13,366 for Modes (1.93x), and 39,118 vs 24,144 for SymbolicVariable (1.62x). These include JSON/Python/native transport and do not measure direct typed performance or an integration-caused speedup. Gates use the same existing source-built rust-anything as previous checkpoints, honoring configured native C++ size sources; its fingerprint is recorded in validation. No original source, generated binding, recording, known difference or float tolerance changed.

Consequences: The leaf integration is complete. Stop at this checkpoint. The next bounded work is the AST/reference foundation's concrete adapter/coverage plan and subsequent separately approved port, including full MemoryAccess origin data and real expression references. No AST graph, callback/engine behavior, instruction execution, solver or LLVM capability is implied by this checkpoint.

## ADR-015: Concrete AST/reference observation adapter and coverage plan

Status: native adapter/planning checkpoint completed (2026-11-21); bounded Rust implementation proposed, awaiting approval.

Context: The user requested continuing with rust-anything after ADR-014. Its next bounded work is the concrete graph/reference adapter and coverage plan, before graph implementation. The previous six-kind design required real expression objects, complete MemoryAccess origins, deep lifetime evidence and explicit treatment of raw parent order/cycles.

Planning decision: Build a separate Python/native observation seam for INTEGER, BV, VARIABLE, BVADD, BVXOR and REFERENCE, native context/pool/mutation/copy operations, real SymbolicExpression and complete MemoryAccess values/LEA sharing. Analyze the thin adapter and prepare rust-anything-compatible inputs without generating an unapproved Rust graph scaffold. Reuse existing core dependencies and retain original source and recordings. The [concrete next-unit plan](ast-foundation-plan.md) proposes one coupled graph/model implementation and a shared plain core target; this ADR records the proposal and native evidence, not user approval of the implementation or its bounded input domain.

Evidence: [Validation](ast-foundation-planning/validation.json) reproduces 662 native scenarios (12,916 operations) twice with exact agreement, all 512 legal widths and 32 native error messages (54 observations). Six unchanged original method bodies contribute 316 operations and 336 independent Python-native vs C++-native query checks across two runs. Eight more architecture-independent MemoryAccess methods run twice without capture. All six original native allocation/lifetime tests pass twice, with the exact six retained fixture substitutions. The selected-function error inventory names exclusions rather than claiming all-source branch coverage.

Sixty isolated depth probes run twice. Forty-eight pass with 64 MiB stack, including boundary depths 9,999/10,000/10,001 and 19,999/20,000/20,001, intermediate handles, explicit/no garbage, and duplicate/unroll/printing at 10,001/20,001. Of twelve 256 KiB-stack probes, six at depth 512 pass and six at 10,001 exit with native stack overflow. These failures are reported, not normalized or adopted as required Rust crashes. Without garbage, depth anchors keep native contexts alive. Deep printer observations use byte counts/FNV1a digests; ordinary corpus strings are complete.

Preservation: The original remains clean at its pinned commit. All 39 prior source fingerprints, 15 helper source/header fingerprints and 169 baseline artifacts match. The regenerated map shows eight existing ports with no upstream changes and one pending adapter, ast_foundation.py. No production Rust implementation, manifest, generated binding, prior recording, registry dependency, known difference or tolerance changed. ADR-014 gates/tests remain historical evidence; this native planning checkpoint has no new Rust gate/diff/benchmark result.

Consequences: Review and approve the concrete next unit before bridge/record/Rust graph implementation. Its proposed domain is finite acyclic graphs with sharing, complete values and native parent relations; raw address-dependent parent-vector order, order-dependent partial propagation among several failing ancestors, arbitrary cycles and native null-pointer undefined behavior remain deferred. The normal-allocation error inventory excludes unreachable allocation failures and out-of-domain arrays. Other node families, Context/callback orchestration, engines, instruction execution, solver/LLVM capabilities and additional platforms remain later checkpoints. No intentional behavior difference is accepted by this planning ADR.

## ADR-016: Implement the bounded AST/reference foundation

Status: completed (2026-11-21).

Context: The user requested continuing with [the concrete AST/reference foundation plan](ast-foundation-plan.md). At approval, ADR-015 had completed the native observation adapter and coverage checkpoint, and the plan defined a finite, acyclic-with-sharing scope with already-verified binding-free dependency cores.

Decision: Accept the plan's next unit and implement its six supported node kinds, contexts, real SymbolicExpression, and full MemoryAccess in one coupled production model. Bridge and record `ast_foundation.py` before coding, preserve all recorded native behavior with no approved differences, provide a plain `ferriton-ast-foundation-core` target using the same `port.rs`, run the planned native and consumer checks, and stop after this checkpoint.

Consequences: The bounded checkpoint passes an exact 879/879 diff and 12/12 AST gate. The plain core is verified through an external consumer; the locked workspace tests, clippy and release build pass. The checkpoint README records native revalidation, shadow-mode results and bridge benchmark limits. The accepted scope and exclusions remain as stated in [ast-foundation-plan.md](ast-foundation-plan.md): arbitrary cycles, raw address-dependent parent-vector ordering, unsupported node families, solver/LLVM capabilities, and engine orchestration are deferred.

## ADR-017: Plan the scalar bitvector AST extension

Status: native planning checkpoint completed (2026-11-21); implementation proposed, awaiting approval.

Context: The user requested continuing with rust-anything after ADR-016. The
next graph dependencies can reuse the existing numeric operations and model,
but factory shortcuts, hashes, printers and mutation behavior require their
own source-derived contract and native observations before Rust implementation.

Planning decision: Prepare [one 17-kind scalar operator extension](ast-bitvector-plan.md),
covering arithmetic, bitwise and shifts. Add a separate native observation seam
generated from the fingerprinted foundation transport, preserve the old seam
and recordings, research native risks, and analyze the new adapter. Propose
extending the existing shared graph implementation with a verification-only
facade and a checked numeric evaluated-value constructor that preserves cached
high bits. This ADR accepts no new behavior difference and records no approval
to implement the proposed Rust extension.

Evidence: [Validation](ast-bitvector-planning/validation.json) passes 2,137
native scenarios twice, 125,431 operations per corpus, all 512 widths for each
of the 17 new kinds, all three representations, and all 31 reachable selected
operator-init error messages. Including generic setChild errors, 33 distinct
native messages are observed. Twelve unchanged original methods are captured
twice, contributing 1,996 operations and 2,284 independent Python-native vs
C++-native query checks across both runs. Four SX/ZX-containing originals run
twice without capture; no original UREM test exists, and solver assertion
branches do not run on the disabled oracle. Each new kind has hash-level
511/512/513 observations; no additional deep native lifetime claim is made.

Preservation: All 879 retained foundation observations match both native seams.
The original remains clean at its pinned commit. All 39 prior source hashes,
15 native helper source hashes and 150 baseline source/configuration/corpus
artifacts match. The map reports nine existing ports with unchanged originals
and one pending adapter. Production Rust, manifests, generated Rust bindings,
prior recordings and registry dependencies are unchanged. Prior Rust gates
remain historical, not freshly executed at this native planning checkpoint.

Consequences: Preserve BVOR's mixed-width/unmasked quirk and the factory's full
shift-count comparisons versus node u32 truncation. Reuse the single AST model
and numeric evaluator through an explicit raw-cache boundary. The concrete plan
requires exact new and retained diffs, new/foundation/numeric gates, a plain
consumer, small-stack checks, benchmark/shadows and locked workspace checks.
Other node families, arbitrary cycles, raw parent order, multiple failing
ancestor ordering, arrays, null-pointer undefined behavior, engines,
solver/LLVM capabilities and additional platforms remain outside this unit.
Wait for approval of the concrete plan and this implementation unit before
bridge/record/Rust changes, as required by rust-anything's plan checkpoint.

## ADR-018: Implement the scalar bitvector AST extension

Status: completed (2026-11-21).

Context: The user explicitly approved the concrete ADR-017 plan and its next
17-kind implementation unit.

Decision: Implement [ast-bitvector-plan.md](ast-bitvector-plan.md) as one coupled
checkpoint, including the shared graph extension, checked raw evaluated-value
numeric boundary and new verification facade. Preserve prior recordings and
original source, require the specified exact diffs, gates, consumer, small-stack,
shadow and locked workspace checks, then stop before the next node family.

Consequences: Claim codex-ast-bitvector-2026-11-21 is complete. The bounded
implementation passes exact new, foundation and numeric diffs and gates; the
plain consumer, deep small-stack cases, all shadow modes and locked workspace
checks pass. The original quirk/domain decisions remain in force. No intentional
difference, numeric tolerance, new registry dependency or engine implementation
was introduced. The bridge benchmark is 0.83x the Python adapter, so it is not
a speedup; typed-core performance was not measured.

## ADR-019: Characterize and plan the seven bitvector transform kinds

Status: native planning checkpoint completed (2026-11-21); concrete Rust
implementation proposal awaiting approval.

Context: The user requested continuing with rust-anything after ADR-018. The
next bounded work is another graph family's source research, adapter and
coverage plan before implementation. The seven transformations reuse the
existing graph and operators; symbolic rotation and concat/extract
simplification make a separate numeric-only port insufficient.

Planning result: [ast-transform-plan.md](ast-transform-plan.md) proposes BSWAP,
BVROL, BVROR, CONCAT, EXTRACT, SX and ZX in the single shared model. The new
native seam calls the pinned original, with binary/vector/list concat and
u32/AST rotation overloads. It preserves all prior transport sources. Explicit
extern-template declarations use the DLL's exported collection factories,
avoiding local instantiation of an unexported private simplifier.

Evidence: [validation](ast-transform-planning/validation.json) passes 1,870
native scenarios twice (75,817 operations per run), with all thirteen reachable
selected initialization errors and seventeen distinct native messages. Width,
mode, identity, full printers, raw OR composition, INTEGER narrowing,
mutation/error state, references/contexts and all seven hash levels
511/512/513 are covered. Twenty unchanged original test methods are captured
twice, including four previously uncaptured SX/ZX-containing evaluator methods;
the capture has 2,815 operations per corpus and 3,192 independent native Python
vs C++ query checks across both runs. Solver assertions remain unavailable.

Preservation: All 879 foundation and 3,227 scalar cases match their retained
native seam and this seam. All 180 prior artifacts and 39 original-source hashes
match; the original is clean at its pin. The canonical map shows ten unchanged
ports and one unported adapter. Production Rust, manifests/lockfile, generated
bindings, previous recordings, known differences and tolerances are unchanged.
No fresh Rust gate/diff/benchmark is claimed.

Proposed contract: Retain the established finite-acyclic positive-width domain;
distinguish rotation overloads/modes and receiver contexts, preserve raw cached
values and exact failures/text, and allow native u32-wrapping extensions whose
result is 1..512 (for example `0xffffffff + 8 -> 7`). Width-zero scalar execution
and other deferred/undefined behaviors remain excluded. This proposal requires
explicit approval, including its wrapped-positive domain, before bridging and
Rust implementation. The next unit must reuse existing graph ownership, pass
new/retained gates and diffs, typed consumer/small-stack/shadow/workspace checks,
and stop at its own checkpoint. No new registry crate or capability is proposed.

## ADR-020: Implement the seven bitvector transform kinds

Status: accepted and implementation checkpoint completed (2026-11-21).

Authorization: The user's `$rust-anything 繼續` continues the concrete ADR-019
implementation plan. Claim `codex-ast-transform-2026-11-21` covers this single
unit, including native positive u32-wrapped extension widths and all completion
checks in [ast-transform-plan.md](ast-transform-plan.md).

Decision: Extend the existing shared graph with BSWAP, BVROL, BVROR, CONCAT,
EXTRACT, SX and ZX; use a generated verification facade and the existing
binding-free core. Preserve the established exclusions, recordings, exact
behavior and original sources. Stop after this implementation checkpoint.

Result: [The implementation checkpoint](ast-transform-integration/README.md)
extends the single shared graph to 30 kinds and adds the generated transform
verification facade. New exact diff is 2,081/2,081; foundation 879/879, scalar
3,227/3,227 and numeric 3,409/3,409 remain exact. All four gates pass 12/12;
the foundation gate scans the actual 4,153-line shared source. There are no
known differences or tolerances, and no unsafe code or new registry dependency.

Validation: All four shadow modes match the complete new corpus. A standalone
plain Rust consumer composes every new kind, symbolic rotations, expressions
and real memory LEA handles; its normal closure excludes Python/JSON. Its three
tests and empty-directory release subprocess pass, including 20,000 successive
transform nodes plus references on a 256 KiB stack with iterative render,
traversal, duplicate/unroll and release. Locked workspace formatting, clippy,
119 tests and release build pass.

Native and preservation: 1,870 native scenarios repeat exactly twice (75,817
operations each), observing all 13 reachable selected init errors and 17
messages. Twenty unchanged methods repeat twice with 3,192 independent native
Python/C++ checks; 4,106 earlier cases revalidate. The original is clean and
39 source-lock plus 15 native inventory hashes match. All 18 planning artifacts
are unchanged. Of 180 baseline artifacts, 175 are byte-identical; five expected
implementation/build/history changes are individually recorded in
[validation.json](ast-transform-integration/validation.json). Previous corpora,
generated bindings, historical reference map and registry versions/checksums
are preserved. The canonical map now measures 11/11 adapters, unchanged upstream.

Timing: The new corpus measures original 362,073 ns/scenario and Rust 247,175
ns/scenario, 1.46x including JSON/PyO3 transport. This does not establish typed
core speed; ADR-018's separate scalar bridge result remains 0.83x. Later graph
families, engines, instruction execution, solver/LLVM and whole-library cutover
remain open. This claim is complete; stop before the next family plan.

## ADR-021: Characterize and plan comparison, logical and ITE kinds

Status: native planning checkpoint completed (2026-11-21); implementation
proposal awaiting approval.

Context: The user's rust-anything continuation after ADR-020 starts the next
bounded family plan. Claim `codex-ast-predicate-plan-2026-11-21` is complete.
The existing production graph still supports thirty kinds.

Planning result: [ast-predicate-plan.md](ast-predicate-plan.md) proposes one
sixteen-kind extension: eight signed/unsigned comparisons, EQUAL, DISTINCT,
IFF, ITE, LAND, LNOT, LOR and LXOR. Reuse the single shared graph and binding-free
core; add a generated verification facade only after approval. No new registry
dependency, solver substitute or production source change is introduced.

Evidence: [validation](ast-predicate-planning/validation.json) passes 1,341
native scenarios twice, plus four full sequential paired replays against the
same exact baseline: ten executions per scenario, 174,142 operations per run.
All 35 reachable selected initialization errors and 37 distinct messages are
observed. Coverage includes all widths 1..512, complete small comparisons,
logical truth tables, collection overloads, contexts/modes, ITE symbolization
and pre-validation identity, raw u512 caches, references, partial errors/copies,
ancestor init, all printers and depth 511/512/513. Three unchanged original
methods run twice with 180 independent native Python/C++ query checks; the oracle
does not support solver assertions.

Stability finding: A combined reference-chain/LNOT fixture exposed sibling
update progress that depends on native parent pointer order when LNOT throws.
This remains outside the established address-order contract, even with just
one failing branch. Separate successful-chain suppression and single-path
failure/recovery fixtures preserve the intended observations. Equivalent roots
are independent to avoid inherited self-parent links. No output normalization,
known difference, tolerance or existing Rust recording change is used.

Preservation: All 6,187 prior foundation/scalar/transform cases match their old
and new native seams. All 266 baseline artifacts, 39 source-lock and 15 native
inventory hashes match; the original remains clean at its pin. The prior
canonical map is preserved separately; the regenerated map shows eleven
unchanged ports and the pending `ast_predicate.py` adapter. Production Rust,
manifests, lockfile, prior recordings/bindings and earlier reports remain exact.
No fresh Rust gate, differential or benchmark is claimed at this native checkpoint.

Proposed contract: Preserve the current finite-acyclic positive-width domain,
logical/BV distinction, native ITE mode selection before argument validation,
receiver versus operand contexts, raw caches, partial-error writes and exact
printers. All existing exclusions remain. The implementation must pass the
new/retained diffs and gates, typed standalone/deep-small-stack consumer,
shadow/benchmark and locked workspace checks in the plan. Await approval of
this plan and its single implementation unit before bridge/record/Rust edits.

## ADR-022: Implement comparisons, logical nodes and ITE

Status: accepted and implementation checkpoint completed (2026-11-21).

Context: The user requested continuing with rust-anything after ADR-021 prepared the concrete sixteen-kind plan and native observations.

Decision: Implement that one approved plan, including native ITE pre-validation identity, logical versus scalar types, raw comparison caches, mutable errors, reference suppression, contexts, overloads and exact printers. Extend the one shared graph source and its binding-free core. Use a generated predicate verification facade, recorded before Rust edits, retaining all old recordings and generated bindings.

Consequences: Require new and retained exact diffs/gates, bridge benchmark and all shadow modes, a pure typed consumer and 20,000-depth mixed graphs on 256 KiB, locked workspace/consumer checks and native/preservation audits. Stop after this implementation checkpoint. Deferred graph families and engines remain unapproved for implementation.

Implementation checkpoint: [ADR-022 evidence](ast-predicate-integration/README.md) passes new diff 1,554/1,554 and five gates 12/12, retaining foundation 879, scalar 3,227, transforms 2,081 and numeric 3,409 exact cases. The single production graph now supports 46 kinds, with eight focused new tests; locked workspace checks pass 165 tests and release. The standalone consumer exercises all kinds, search, expressions and real LEA handles with no Python/original/JSON in its dependency closure, plus 20,000 mixed nodes on a 256 KiB stack in an empty-directory release subprocess. All four shadow modes agree, with zero mismatches.

The initial 1,552-case recording remains an exact byte prefix after two native copy/reference scenarios were appended. Normal copied references retain cached snapshots without registering their expression root until explicit init, matching original shallowCopy; no propagation improvement was introduced. Native revalidation matches 1,341 scenarios ten times each (174,142 operations per run), all 35 reachable selected errors, three unchanged original methods and 6,187 prior graph cases. All 39 source-lock and 15 native inventory hashes match, and original/planning evidence and prior recordings/generated bindings remain intact.

Bridge timing is 2,707,100 ns original versus 2,288,733 ns Rust (1.18x), including JSON/PyO3 transport. Typed-core performance remains unmeasured; historical scalar 0.83x and transform 1.46x samples remain separate. No tolerance or known difference was added. The canonical map measures twelve adapters, all ported with no changed originals; this does not complete ARM execution or whole-library cutover. Stop here before planning another family.

## ADR-023: Characterize and plan non-array statements and bindings

Status: native planning checkpoint completed (2026-11-21); concrete Rust
implementation proposal awaiting approval.

Context: The user's rust-anything continuation after ADR-022 starts the next
bounded source-derived plan. Claim `codex-ast-statement-plan-2026-11-21`
completes this native checkpoint. The production graph still has 46 kinds.

Proposal: [ast-statement-plan.md](ast-statement-plan.md) describes one six-kind
extension: ASSERT, COMPOUND, DECLARE, FORALL, LET and STRING. They require no
arrays or solver/engine services and would complete all 52 non-array graph
kinds. Reuse the same shared source and binding-free target, with a generated
verification facade after approval. No new registry dependency, replacement
solver/AST, production source or generated wrapper change is introduced.

Evidence: [Native validation](ast-statement-planning/validation.json) passes
783 scenarios ten times each (39,574 operations per run): an initial pair plus
four complete paired sequential histories, with no normalization. All ten
selected init errors and three DECLARE printer throw sites are observed, with
13 distinct messages. Coverage includes all widths 1..512, three printers,
byte-sensitive STRING hashes/UTF-8/NUL/empty payloads, contexts/modes/identity,
collection overload/order/repeated binders, aliases, raw LET cache propagation,
partial errors/copies, extra children, parent init, reference-root suppression,
search/unroll and depth/hash boundaries. Three whole unchanged original
representation/duplication methods run twice with 1,032 Python/C++ query checks.

Derived rules: Only FORALL is logical; its cached evaluation is always zero.
ASSERT is nonlogical despite its logical child. LET is nonlogical and copies
its body's raw caches without alias substitution. STRING/COMPOUND have defined
zero-width metadata. STRING init ignores children, but generic copy rewiring
can register them. Native Python duplicate calls newInstance with true and
unrolls references, distinct from normal C++ duplication. Invalid FORALL binder
printing is UB and excluded; DECLARE invalid-sort printer messages are retained.

Proposed string boundary: The typed core follows the C++ length-aware
std::string/stream contract for valid UTF-8, including embedded NUL and current
Windows signed-char hashes. Eight extra Python/C++ hash/text checks agree; two
NUL fixtures explicitly show the original Python constructor's C-string
truncation. That transport truncation is not proposed for the typed C++ core
port. This concrete domain distinction, plus metadata width zero, is part of
the pending implementation approval; no old recording is changed.

Preservation: All 7,741 prior graph cases match old and new native seams. The
original is clean at its pin, with 39 source-lock and 15 native inventory hashes
intact. All 609 baseline artifacts are retained: 605 stay exact at their old
paths, and four checkpoint documents are archived before updates. Production
Rust, manifests/lockfile, prior recordings/generated bindings and previous
reports remain byte-identical. The canonical map now measures thirteen
adapters, twelve unchanged ports and one pending adapter. No fresh Rust
gate/diff/benchmark is claimed at this native-only checkpoint.

Consequences: Await approval of this concrete plan and single implementation
unit before bridge/record/Rust edits. Require all completion checks in the plan:
new plus five retained gates/diffs, a pure all-52-kind/deep-small-stack consumer,
complete shadows/bridge benchmark, locked workspace/consumer checks and native
preservation audits. All existing exclusions remain; array/engine families,
solver/LLVM, other platforms and whole-library cutover are separate work.

## ADR-024: Implement the six remaining non-array AST kinds in the shared graph

Status: accepted and verified (2026-11-21). The user's explicit "開始實作"
instruction approves the concrete ADR-023 plan and this single unit, including
defined zero-width metadata and the C++ length-aware UTF-8/NUL contract.

Context: ADR-023 characterized ASSERT/COMPOUND/DECLARE/FORALL/LET/STRING using
783 scenarios and 39,574 operations/run, ten exact native executions each,
three unchanged original methods with 1,032 independent Python/C++ checks,
all ten selected init errors and all three DECLARE printer throw sites. The
existing production graph had 46 kinds and the required ownership/value APIs.

Decision: Extend only `ast-foundation-unit/src/port.rs`, shared by the
binding-free `ferriton-ast-foundation-core` target. Add typed factories, payload
access, native initialization/hash/category/context rules and iterative printer
dispatch for these six kinds. The generated `ast-statement-unit` bridge is a
verification facade over that same source. Preserve native error/mutation
ordering, stale caches, extra children, counted weak parents, copies/unroll,
reference suppression and mode/collection identity.

Only FORALL is logical among the new kinds and its cached evaluation is zero.
LET copies raw body width/evaluation without alias substitution; ASSERT remains
nonlogical. COMPOUND/STRING and applicable LET bodies retain defined metadata
width zero. STRING preserves raw native bytes and embedded NUL, hashes signed
chars on the supported Windows target and ignores attached children during
init; generic copies can nevertheless register those children. The original
Python constructor's NUL truncation stays a documented transport boundary,
separate from the approved C++ core contract. No solver behavior is invented.

Verification: All 994 new cases were recorded before Rust edits and preserved
exactly, including generated boundary inputs and all planning inputs. Six gates
pass 12/12; exact diffs are statement 994/994, predicate 1,554/1,554, transform
2,081/2,081, scalar 3,227/3,227, foundation 879/879 and numeric 3,409/3,409.
The foundation gate scans the actual 5,658 Rust code lines against 4,907 native
lines across eight sources; facade size checks are not production-size evidence.
Seven focused shared-model tests and 222 locked workspace tests pass alongside
fmt/clippy/release. The standalone consumer composes all 52 kinds, expressions
and real LEA handles, with no Python/original-runtime/JSON normal dependencies;
three tests and locked checks pass. Its empty-directory release subprocess
exercises 20,000 mixed nodes on 256 KiB through render/traverse/search/copy/
unroll/release and verifies weak-context reclamation after garbage processing.
All six corpora pass old/shadow/new/kill-switch modes with zero mismatches.

The new bridge workload measures original 5,114,726 ns/scenario versus Rust
4,559,179 ns/scenario, or 1.12x. This includes JSON/PyO3 transport; typed-core
performance remains unmeasured. Historical scalar 0.83x, transform 1.46x and
predicate 1.18x benchmarks remain separate unchanged workload measurements.

Preservation: Native histories, original methods, string-boundary evidence and
all 7,741 prior graph cases are revalidated. The original remains clean at its
pin, with 39 source-lock and 15 native inventory hashes matching. The
670-artifact baseline is retained, with changed files archived at their exact
original bytes and all deliberate changes individually audited. Previous
recordings, generated bindings and planning/
historical reports remain unchanged; registry dependency identities are equal.
There is no normalization, tolerance, known recorded difference or cutover.
See [checkpoint](ast-statement-integration/README.md) and
[validation](ast-statement-integration/validation.json).

Consequences: Claim `codex-ast-statement-2026-11-21` is complete. All 52
non-array kinds now share the production graph. Stop at this implementation
checkpoint. ARRAY/SELECT/STORE and array declarations need their own native
plan; engines, callbacks/Context, IR and ARM execution remain open. Existing
acyclic/ordinary-allocation/UTF-8 and undefined-printer/pointer-order exclusions
remain. Solver/LLVM, additional platforms and whole-library cutover remain
separate decisions. No next-family work is authorized by this checkpoint.

## ADR-025: Implement ARRAY/SELECT/STORE in the shared graph

Status: accepted and verified (2026-11-21). The user's approval authorizes the
concrete ADR-024 array plan and the single `ast_array.py` verification unit.

Context: Native characterization established the ARRAY/SELECT/STORE contract
and recorded 166 Rust cases before production edits. ARRAY and STORE have
zero-width AST metadata; index size remains a full `u32`. ARRAY and STORE are
array-category nodes, SELECT is an eight-bit scalar node, and address lookup
casts to the low 64 bits. Sparse memory is excluded from AST hashes. STORE
copies the source memory map and writes one byte; direct ARRAY writes do not
refresh cached SELECT values or older STORE snapshots. Concrete-index and
explicit-index-node constructors retain different error precedence. DECLARE
accepts ARRAY and rejects STORE.

Decision: Add node types 257/263/269 and their shared constructors,
initialization, sparse-memory operations, category/index-size accessors,
declaration behavior, and SMT/Python/Pcode printers to the one production
graph in `ast-foundation-unit/src/port.rs`. The new `ast-array-unit` facade
imports that shared implementation. Keep JSON/PyO3 in verification transport;
the binding-free core and external consumer share the same graph. No solver,
execution engine, LLVM or memory engine is added.

Verification: The new unit passes gate 12/12 and exact diff 166/166. Its
focused shared-model tests cover memory/hash independence, snapshot isolation,
low-64-bit lookup and width validation. Shadow, old and new modes replay all
166 cases with zero mismatches. The bridge-inclusive benchmark measured
117,516 ns original versus 66,039 ns Rust (1.78x). The binding-free external
consumer passes seven tests, clippy and release build. Workspace formatting,
locked check and locked tests pass. Retained diffs are exact: foundation
879/879, bitvector 3,227/3,227, transform 2,081/2,081, predicate 1,554/1,554,
statement 994/994 and numeric 3,409/3,409. The current foundation and numeric
gate runs pass all checks except the adapter-size ratio (6,040 Rust lines vs
31 adapter lines; 433 Rust lines vs 54 adapter lines); their recorded behavior,
build, tests, formatting and clippy all pass. No behavior differences,
normalization or tolerance are configured.

Consequences: Claim `codex-ast-array-2026-11-21` is complete. The shared graph
now includes the bounded array family and the adapter is ported. Stop at this
checkpoint. Symbolic memory/execution engines, callbacks/Context, IR and ARM
execution remain open; solver/LLVM, other platforms and full-library cutover
remain separate decisions. No next implementation unit is started here. See
the [checkpoint](ast-array-integration/README.md), [plan](ast-array-plan.md)
and [native validation](ast-array-planning/validation.json).

## ADR-026: Characterize and plan the PathConstraint value object

Status: native planning checkpoint completed (2026-11-21); the single Rust
implementation proposal awaits approval.

Context: The user's rust-anything continuation after ADR-025 authorizes the
next concrete planning checkpoint. The 55-kind shared AST graph is present;
the source-derived dependency closure shows that native PathConstraint needs
only shared AST handles and primitive metadata. It can be characterized before
the larger Instruction/PathManager/SymbolicEngine integration. Claim
`codex-path-constraint-plan-2026-11-21` records this bounded native work.

Planning decision: Add a direct native observation seam linked to the same
pinned Triton DLL, a thin `path_constraint.py` adapter, exact native input/output
corpus, independent contract assertions and one implementation plan. Reuse the
retained AST seam without changing its sources. Preserve vector order, raw
flags/addresses, first-taken getters, five exact errors, null append atomicity,
full-u32 thread IDs, native length-aware UTF-8/NUL comments, independent copied
containers and shared mutable AST ownership/identity. Strong branch owners are
not graph parents. No registry dependency, alternate graph or solver is needed.

Evidence: [Validation](path-constraint-planning/validation.json) passes 662
scenarios ten times each, 8,270 operations/run, all 55 native kinds in all three
printers, every one of the five throw sites and five unchanged original getter
method bodies run twice with a documented native replacement fixture. All
8,901 prior foundation/scalar/transform/predicate/statement/array recorded
results match byte-for-byte through the new seam. Source/DLL/pin checks and
the 793-artifact preservation audit retain production Rust, manifests,
lockfiles, generated bindings, prior corpora and previous reports. The original
stays clean at `0ff0315021c416995e169334b25eb84f818caaeb`; 39 source-lock,
17 compiled-source and four additional source/test hashes are checked. The
measured map has fourteen exact existing ports, no stale originals and only
the new PathConstraint adapter pending. No new Rust gate/diff/benchmark is
claimed by native observations.

Proposal: [path-constraint-plan.md](path-constraint-plan.md) adds that one value
object to the existing shared source and binding-free core, with a generated
thin verification facade after approval. Require bridge/record before Rust
edits, exact new/retained behavior, every required gate, benchmark and all shadow
modes, typed standalone/deep-small-stack tests and locked workspace checks.
Retain the incoming foundation/numeric size-ratio findings explicitly; the
documented source-built tool honors their existing native `size_sources` and
must be fingerprinted/revalidated before a later complete gate claim. Do not
waive checks or alter old recordings.

Consequences: Claim is complete; await approval of this concrete plan and
single implementation unit. The original x86-processing fixture, full test
suite, PathManager algorithms, Instruction effect model, symbolic state,
taint, callbacks/Context, IR, ARM execution and solver/LLVM remain outside this
value-object checkpoint. No new implementation unit is claimed.

## ADR-027: Implement PathConstraint on the shared AST core

Status: accepted; implementation checkpoint complete (2026-11-21).

Context: The user explicitly approved ADR-026's bounded plan with
"開始實作". Claim `codex-path-constraint-2026-11-21` owns this implementation.
The native class depends only on existing shared predicates and primitive
metadata; PathManager and execution-engine integration remain separate.

Decision: Add private-field `BranchConstraint` and value `PathConstraint` to
the existing `ast-foundation-unit/src/port.rs`, exposing the identical source
through `ferriton-ast-foundation-core`. Generate `path-constraint-unit` from
the native adapter; its port file is a thin verification facade, and generated
bindings stay unchanged. Record 891 native cases before Rust edits, including
18 inputs captured while running original getter methods and malformed
transport assertions. No registry dependency or parallel graph is added.

Preserve ordered verbatim branch metadata, first-taken selection, all-false and
empty failures, all five exact native error messages, null append atomicity,
full-u64 addresses, full-u32 thread IDs with undefined `u32::MAX`, native
length-aware UTF-8/NUL comments, independent copied metadata/containers and
shared mutable predicate identity. Strong owners add no AST parent. Assignment
releases replaced ownership; returned predicate handles retain ownership.
Safe Rust prevents aliased mutable self-borrows; the observation seam covers
native self-assignment through a value snapshot before replacement.

Evidence: [Implementation checkpoint](path-constraint-integration/README.md)
and [validation](path-constraint-integration/validation.json) record new diff
891/891, all eight gates 12/12, retained diff 12,310/12,310, 40 shadow mode
replays with zero mismatches, locked workspace formatting/check/clippy/tests/
release and 330 passing workspace tests. Five focused model tests plus four
external binding-free consumer tests cover the contract. The release consumer
runs in an empty directory and releases three independent 20,000-deep mixed
graphs on a 256 KiB stack, respecting the native context depth-anchor garbage
policy. Its dependency graph has neither PyO3 nor serde_json. All 662 native
scenarios repeat byte-for-byte ten times; five original getter methods run
unchanged twice against the documented replacement fixture on native and Rust.

The bridge-inclusive observation benchmark is 199,129.85 ns native versus
101,132.14 ns Rust, 1.97x. This does not measure ARM instruction throughput.
The documented source-built rust-anything executable is fingerprinted in
`path-constraint-integration/tool.json`; existing native `size_sources` make
the retained foundation/numeric size checks pass without altering their
configuration, source algorithms or old recordings. Prior ADR-025 findings
remain historical evidence; no check is waived. The 813-artifact baseline and
archive preserve old recordings, generated bindings, native seams and reports.
Root workspace manifests add only the local facade; existing lockfile package
records remain unchanged. Shared production changes are additions only.

Consequences: Claim `codex-path-constraint-2026-11-21` is complete. Stop after
this one unit. All fifteen observation adapters have exact recorded Rust ports
and none is stale; this is not a complete C++ engine inventory or whole-library
cutover. Existing finite acyclic/native-defined allocation and accepted UTF-8
limits remain. Instruction effects, PathManager, symbolic state, taint,
callbacks/Context, IR/ARM execution and solver/LLVM remain later work. No next
implementation unit is claimed.

## ADR-028: Characterize and plan native Instruction / OperandWrapper

Status: native planning checkpoint complete (2026-11-21); the single Rust
implementation and its explicit boundaries await approval.

Context: The user's rust-anything continuation after ADR-027 authorizes the
next concrete planning checkpoint. Instruction's data/effect dependencies are
already present in the shared graph, expressions, native MemoryAccess and
architecture value types. This bounded unit can precede PathManager and the
execution engines. Claim `codex-instruction-plan-2026-11-21` owns native
characterization and one implementation proposal, not production Rust changes.

Planning decision: Add a native extension composed from the frozen AST/path
observation seam, one thin `reference/instruction.py` adapter, deterministic
native inputs/observations and independent contract assertions. Calls target
actual native Instruction/OperandWrapper constructors, setters, copy/assignment,
collection operations and queries; no Context or execution algorithm is added.
Research is [instruction-contracts.md](research/instruction-contracts.md).

Measured native quirks include 16-byte physical opcodes with independent u32
size metadata and retained replacement tails; wrapped u64 next address;
destination-Thumb preservation on assignment; architecture/Thumb/undefined
register retention on clear; all three active/inactive operand payloads;
nullable shared effect ASTs; first-inserted snapshots; native hash collisions
and coarse erase; shared expression writeback; sticky taint and live
symbolization. Copies share graph ownership but own independent containers.
Copy-constructor Thumb is indeterminate natively and is explicitly initialized
before observation; no equivalence is claimed for its uninitialized read.

Proposed scope decision, **not yet accepted**: preserve exact native first-key
group order and all effect membership/cardinality/dedup/removal, but exclude
pointer-dependent iteration within tied groups from equivalence. Native
transport reports a labelled membership projection for these groups, not the
raw pointer sequence. The eventual typed API must expose unordered group
members unless a later explicit ordering decision is accepted. No old
recording normalization, intended bug fix, tolerance or diff waiver is added.

Evidence: [Validation](instruction-planning/validation.json) records 1,003 native
scenarios with 22,568 operations/run, ten identical executions each, all 512
widths, all 55 AST kinds in three representations, both reachable native
Instruction throw sites, native-defined null-root expression errors, and nine
unchanged original getter/constructor methods run twice with a documented
data-only fixture substitution. Invalid-tag throw sites are unreachable via
valid public constructors; do not fabricate private tags for coverage. All
9,792 prior AST/path recordings replay exactly through the extended seam.
The pinned original remains clean, source/DLL/comparator fingerprints pass,
and the 894-artifact baseline preserves production source, manifests,
lockfiles, generated bindings, old recordings/native seams/reports. Only
checkpoint/index documents change. Fifteen existing adapters remain exact and
unchanged; Instruction is the only newly unported adapter among sixteen.

Proposal: [instruction-plan.md](instruction-plan.md) specifies one shared-model
Rust implementation with a generated thin verification facade, bridge/record
before Rust edits, exact new/retained cases, required gates and all shadow modes,
bridge-inclusive benchmark, typed standalone/deep-small-stack consumer, original
selected methods on both backends and locked workspace checks. Use the prior
fingerprinted source-built tool/native size accounting; never waive a gate.

Consequences: This planning claim is complete. Await approval of the concrete
plan and its pointer-order/native-defined-copy boundaries before the first
Rust unit. No fresh Rust gate, diff, benchmark or execution coverage is claimed.
PathManager/symbolic state, taint, callbacks/Context, IR/ARM semantics,
solver/LLVM, additional targets and whole-library cutover remain later work.


## ADR-029: Implement the approved Instruction / OperandWrapper unit

Status: accepted (2026-11-21); implemented and verified (2026-11-22)

Context: ADR-028 completed native planning and the user explicitly replied
“開始實作” to start the concrete single-unit implementation. This accepts the
plan's native-defined-copy and pointer-order boundaries. The original checkout
and pinned DLL remain the oracle; instruction execution is still later work.

Decision: Extend the existing shared `ast-foundation-unit/src/port.rs`, compiled
unchanged by the binding-free core. Add explicit-tag OperandWrapper with all
three payloads, Instruction data/metadata/collections, and first-key ordered
effect groups with unordered identity-based members. Preserve null membership,
first snapshots, native wrapped hashes/collisions, coarse removal, inactive LEA
ownership, destination Thumb assignment, clear omissions, expression writeback,
live symbolization and sticky taint. Native copy's omitted Thumb is safely
initialized false and explicitly set before native comparison. No raw-pointer
tie iteration equivalence is promised. No recording waiver or tolerance is used.

The generated `instruction-unit` is only a verification facade. Native behavior
was recorded before Rust changes: 1,245 immutable cases including 1,003 planned
scenarios and calls captured from nine unchanged original method bodies with
the documented substituted data fixture. `instruction-integration/before.zip`
archives 915 prior artifacts. All previous recordings and generated bindings
must remain exact; existing lock packages and historical evidence are retained.

The new immutable recordings exposed an existing missing array-expression SMT
formatting branch. Follow native `symbolicExpression.cpp:145-167`: declare a
bare ARRAY, define STORE/array references using their native index size. This
is necessary shared dependency behavior for Instruction expression observations;
correct the shared implementation and never change expected output.

Verification: [validation](instruction-integration/validation.json) records
1,245/1,245 new cases and 13,201/13,201 retained cases; all nine gates pass
12/12. All 45 shadow mode runs have zero mismatches. Locked workspace
fmt/check/clippy/tests/release pass with 414 tests. The standalone typed pure
consumer passes four tests and runs from an empty directory, releasing six
independent 20,000-deep mixed arithmetic/reference graphs on a 256 KiB stack.
Nine selected unchanged original methods run twice on both backends, with 27
malformed transports rejected. The 1,003 planned native scenarios replay ten
times each identically; all 9,792 retained AST/path cases also match the
extended native seam. Source/DLL/comparator fingerprints and the clean pinned
checkout pass. No new registry package or existing lock package changed.

The bridge-inclusive observation benchmark is 163,314.54 ns native versus
157,416.22 ns Rust, 1.03747x (reported as 1.04x). This is adapter observation
throughput, not ARM execution performance. The 915-artifact preservation audit
retains existing recordings, generated bindings, native seams and historical
reports; documented shared-source/workspace/index changes and the tool-owned
foundation diff history are the only prior-artifact changes.

Consequences: This single implementation claim is complete. The measured map
has sixteen exact ports and no stale or unported observation adapter; it is
not a C++ engine inventory or a whole-library cutover. Stop at this checkpoint.
PathManager/symbolic state, taint engines, Context/callbacks, IR/ARM execution,
solver/LLVM and unified library cutover remain later separately planned work.


## ADR-030: Characterize and plan native PathManager

Status: planning checkpoint complete; implementation approved and completed
under ADR-031.

Context: The user's continuation after ADR-029 advanced to the next bounded
symbolic-path unit. PathConstraint, Instruction, SymbolicExpression, Modes and
the shared AST graph were already available. This planning checkpoint
characterized the actual pinned C++ PathManager before implementation.

Decision: Reuse the shared graph and add PathManager storage, copy/assignment,
thread/range projections, all three push overloads, path-predicate and address
reachability construction, pop and clear. Keep SymbolicEngine allocation,
symbolic registers/memory, taint, Context/callbacks, instruction execution,
solver/LLVM and full-library integration outside this unit. Preserve the
native range boundary behavior, insertion-order folds and reachability output,
mode-filter precedence, shared Modes/AstContext, independent path vectors, and
exact reachable errors. Direct PathConstraint append accepts nonlogical
predicates; a later path query then fails through
`LandNode::init(): Must take logical nodes as arguments.` without undoing the
append.

Evidence: [PathManager plan](path-manager-plan.md), [contract research](research/path-manager-contracts.md)
and [validation](path-manager-planning/validation.json) record the direct
native corpus, repeated observations, selected original tests, retained case
replay, pinned native source checks, adapter map and artifact preservation.
The reference adapter is test infrastructure and does not reimplement the
native algorithms. Rust implementation, bridge/diff/benchmark/gate results are
not claimed at this planning checkpoint.

Consequences: At the planning checkpoint, the Python adapter map had sixteen
exact ports and one unported PathManager observer. ADR-031 records the
subsequent approval and implementation. The adapter map remains distinct from
a Triton C++ engine inventory; broader symbolic state and ARM execution remain
separately scoped.


## ADR-031: Implement native PathManager on the shared AST graph

Status: accepted and implemented (2026-11-22); claim
`codex-path-manager-2026-11-22` complete.

Context: The user approved the bounded implementation after ADR-030. Preserve
the pinned native PathManager contract while reusing the existing AST,
PathConstraint, Instruction, SymbolicExpression and Modes models. Symbolic
register/memory state, taint, callbacks/Context, instruction execution,
solver/LLVM and whole-library cutover remain out of scope.

Decision: Add the ordered PathManager model and its path-predicate and
reachability queries to `ast-foundation-unit/src/port.rs`; the binding-free
`ast-foundation-core` compiles this same source. `path-manager-unit` is a thin
generated Python verification facade over the existing implementation. Keep
the three native push overloads and their distinct validation/filter order,
range boundary behavior, insertion-order predicate folds and address
reachability candidates, mode/context sharing across copies, independently
copied path vectors, and append-before-query failure for nonlogical taken
predicates. Do not introduce a second path model or registry dependency.

Verification: [validation](path-manager-integration/validation.json) records
278/278 exact new cases, all sixteen prior facades rebuilt and replayed for
28,543/28,543 cases, and nine 12/12 gates for the new unit and eight directly
affected facades. The generated shadow passes old/shadow/new/original-kill-
switch modes with zero mismatches. Locked workspace fmt/check/clippy/tests/
release pass with 474 Rust tests; the standalone binding-free consumer passes
its two tests and runs the 20,000-node release probe on a 256 KiB stack from an
empty directory. The bridge-inclusive observation benchmark is 47,445.35 ns
native versus 35,835.68 ns Rust (1.32x). The planning checkpoint's pinned
native observations remain the oracle.

Consequences: This checkpoint implements PathManager behavior over the
existing graph; it does not implement SymbolicEngine allocation or symbolic
register/memory state, taint propagation, Context/callbacks, instruction
execution, solver/LLVM, or a unified Rust library. Stop at this bounded
checkpoint before selecting another unit.


## ADR-032: Record the SymbolicEngine registry contract

Native planning and claim `codex-symbolic-registry-plan-2026-11-22` are complete
(2026-11-22). ADR-033 records the subsequent Rust implementation.

ADR-031 implements PathManager on the shared graph. Its next consumer
is the SymbolicEngine. The pinned native implementation exposes different
cleanup behavior for variables and expressions, and weak table copies interact
with strong AST owners and snapshots.

The bounded registry unit is defined in the
[registry plan](symbolic-registry-plan.md). Preserve separate counters, failure
order, weak ownership, copy and assignment, path sharing, sliced expression
identity, volatile removal, expression symbolization, and concrete values for
undefined-kind variables. The proposed cross-platform contract treats a
collision winner as any matching live variable and treats tainted query results
as unordered. Keep raw pinned observations for review.

The [native report](symbolic-registry-planning/validation.json)
records 528 scenarios repeated ten times, 5,964 operations and 4,903
independent assertions per run, 18 exact error messages, seven original test
methods run twice, and 11,315 retained native observations replayed exactly.
At planning time the map recorded seventeen ports out of eighteen.

## ADR-033: Implement the SymbolicEngine registry on the shared AST

The user approved the registry plan and its ordering rules. The implementation
and claim `codex-symbolic-registry-2026-11-22` are complete (2026-11-22).
[Accepted registry plan](symbolic-registry-plan.md)

`SymbolicRegistry` uses weak ID tables and the existing shared handles. It
keeps the native cleanup order, returns owning snapshots and slices, and
reuses the context for concrete values and expression symbolization. Copies
retain shared AST and mode owners while holding independent registries, ID
counters and path lists. Ambiguous name lookups can return any live match, and
tainted expressions have no guaranteed order.

The new bridge matches 739/739 cases and passes all 12 gate checks. All 28,821
retained cases and 520 Rust tests pass. The bridge benchmark measures a 3.35×
speedup. Register and memory state, taint propagation, callbacks, and instruction
execution are separate engine work. [Validation](symbolic-registry-integration/validation.json)


## ADR-034: Implement SymbolicEngine ARM register state on the shared AST

The user approved the bounded register-state plan and first unit (2026-11-22).
Implementation claim `codex-symbolic-register-2026-11-22` is complete.
[Accepted plan](symbolic-register-plan.md) · [Implementation checkpoint](symbolic-register-unit/README.md)

`SymbolicRegistry` now owns the architecture-sized symbolic register table and
register-facing AST operations. A separate `RegisterState` interface provides
callback-free concrete reads and writes through ARM32 and AArch64 CPU targets;
each AST operation receives the CPU state and the AST core retains no CPU
borrow. Assignment updates expression metadata and returns its concrete value
for caller synchronization. Symbolizing a register initializes the variable,
creates the parent expression, and synchronizes the CPU state.

The native adapter passes 217/217 exact cases and its 12/12 bridge gate. All
four shadow modes replay 217 cases with zero mismatches; the bridge benchmark
is 3.03x. The binding-free consumer tests exercise ARM32 state, AArch64 scalar
and vector aliases, sync values and rejected assignments. Callback dispatch,
decorated operands, instruction execution, taint and symbolic memory remain
separate scope. [Validation](symbolic-register-unit/validation.json)

## ADR-035: Characterize ARM SymbolicEngine byte memory

Native planning claim `codex-symbolic-memory-plan-2026-11-22` is complete
(2026-11-22). The user's continuation advanced from the ARM register
checkpoint to the next unit in wave 3a.

The proposal puts byte expressions and the optional aligned cache in the
shared registry. Both ARM CPU targets share their existing concrete storage
with the new operations. The proposal captures how cached and split reads
diverge after expression replacement or mode changes, and how concrete writes
and concrete clear interact with symbolic entries. The user approved
implementation under ADR-036. [Byte-memory plan](symbolic-memory-plan.md)

The pinned module ran 226 scenarios ten times each for 2,782 operations per
corpus run and six distinct error messages. Two original method bodies passed
twice on each ARM architecture. All 1,835 selected prior native observations
replay exactly and all 127 prior artifact hashes match. The adapter map reports
19 of 20 adapters ported. [Validation](symbolic-memory-planning/validation.json)

## ADR-036: Implement ARM SymbolicEngine byte memory

The approved fixed-address byte-vector memory unit is complete (2026-11-22).
The binding-free registry owns one expression per symbolic byte and caches
aligned expressions by exact address and width. Reads use the cached
expression's current AST when aligned mode is enabled. Otherwise they build the
AST from symbolic byte references and concrete gaps. ARM32 and AArch64
implement the callback-free `MemoryState` trait over their existing concrete
storage. A Context-style concrete write clears symbolic entries after the CPU
accepts it. CPU clear affects only concrete storage.

The PyO3 adapter matches 444/444 recorded cases and passes the 12-check gate.
Each of the four shadow modes replays all 444 cases with zero mismatches.
Array memory, effective addresses, engine copy and removal, remaining C++
area overloads, instruction effects, taint and callback dispatch remain
separate units. [Validation](symbolic-memory-unit/validation.json)

## ADR-037: Characterize fixed-address SymbolicEngine array memory

Native planning claim `codex-symbolic-array-memory-plan-2026-11-22` is complete
(2026-11-22). The user's rust-anything continuation advances from ADR-036 to
the next bounded wave 3a plan. This ADR records native evidence and a concrete
implementation proposal; implementation approval is pending.

The [one-unit proposal](symbolic-array-memory-plan.md) extends the existing
shared registry with a lazily allocated owning memory-array expression, fixed
numeric address reads, symbolization/assignment, concrete writes and
concretization. Reuse the verified ARRAY/STORE/SELECT model and actual ARM CPU
storage. Preserve the native allocation/byte order, GPR-width array indexes,
u64 concrete addresses and origins, shared roots, exact printers and all
mixed-mode state. In particular, enabling MEMORY_ARRAY does not import prior
concrete bytes, and array-mode invalidation leaves an old aligned entry
observable after switching modes. A mixed byte table can expose a zero-scalar-
width array reference or the native CONCAT array error when modes change.

The [native checkpoint](symbolic-array-memory-planning/README.md) records 158
scenarios, 79 per ARM target, repeated ten times: 2,932 operations per run,
1,212 independent assertions, nine exact errors and eight malformed requests.
Three original method bodies pass twice per ARM target with documented ARM
and mode fixture changes. All 30,221 prior native cases replay exactly,
all 39 source-lock hashes match, 15 selected native source files are
fingerprinted and 834 prior artifacts are preserved. The original tracked
worktree is clean at the pinned commit; existing untracked files are untouched.

The checked Python adapter map has twenty ports and this one unported
observer. Its unknown `triton` dependency remains oracle infrastructure; no
production crate is added. No existing Rust implementation, manifest, original
adapter, recording, generated binding or historical checkpoint result changes.
No new Rust bridge/build/diff/benchmark/gate is claimed. The proposal calls out
the CPU/mutability signature integration needed by array reads and
concretization, retained gates and a binding-free consumer before completion.

Wait for approval of this concrete boundary and implementation unit before
bridging or editing production Rust. Effective addresses, symbolic-index
instruction effects, native memory copy/removal and remaining area overloads,
taint, callbacks, ARM execution, solver/LLVM and whole-library cutover remain
separate checkpoints.

## ADR-038: Implement fixed-address SymbolicEngine array memory

Status: accepted; one-unit implementation checkpoint complete (2026-11-22).

Context: The user answered yes to ADR-037's concrete implementation proposal.
Claim `codex-symbolic-array-memory-2026-11-22` owns this bounded unit. The
historical ADR-037 observations, source contracts and pre-implementation
baseline remain unchanged. No effective-address or instruction unit is
started by this approval.

Decision: Extend the existing shared `SymbolicRegistry` with the optional
owning current memory-array expression, lazy reads and fixed numeric
symbolization/assignment/concretization. Reuse ARRAY/STORE/SELECT and actual
CPU memory. `MemoryState::gpr_bit_size()` supplies the array index width from
the existing ARM32/AArch64 CPUs. Reads now take mutable registry access;
concretization receives the CPU and returns `Result`, as do concrete area
writes. Adapt all old callers without changing their observation schema.

Preserve ARM32's 32-bit array aliasing alongside u64 concrete addresses and
origins, byte allocation order, expression identities/comments, live-variable
and retained-read behavior, stale aligned owners and mixed array/bitvector
maps. Enabling array mode does not import concrete bytes. Concrete writes
synchronize the CPU before appending concretization stores. Fix two graph
gaps exposed by the recordings: native CONCAT array rejection with partial
initializer state, and Pcode array references printed as `Memory`.

Evidence: [Implementation checkpoint](symbolic-array-memory-integration/README.md)
and [validation](symbolic-array-memory-integration/validation.json) record
377/377 new exact cases, all twenty retained adapters rebuilt with
30,221/30,221 cases exact, seventeen direct gates passing all twelve checks,
and four shadow modes with 377 cases each and zero mismatches. The native
checkpoint repeats 158 scenarios ten times for 2,932 operations and 1,212
independent assertions per run; the three original method bodies pass twice
per ARM target. Nine exact native errors, the pinned module, 39 source-lock
hashes, 15 selected source hashes and the original tracked worktree are checked.

Locked/offline workspace fmt/check/clippy/tests/release pass, with 549
workspace tests and twelve isolated core tests. The isolated verification
observer compiles without its ARM observer feature. Two standalone consumer
tests and a release subprocess exercise both actual CPU cores, 10,000 stores
each with over 20,000 STORE/REFERENCE levels, retained snapshots, traversal,
evaluation, unrolling, all printers and release on a 256 KiB stack. The AST
core's normal dependency closure excludes Python, JSON and the oracle; the
CPU cores retain their established JSON decoder and Capstone dependencies.
The typed memory consumer calls neither JSON observations nor an oracle.

The bridge-inclusive benchmark, measured after compiler workloads completed,
is 421,733.42 ns native versus 320,853.78 ns Rust per case, 1.31x. This is an
adapter measurement, not typed-core or ARM instruction throughput. No semantic
difference or tolerance is accepted, and no production caller is switched to
the verification shadow.

Tooling: The source-built rust-anything executable has the identical SHA-256
recorded by ADR-027/029 and honors the retained native `size_sources` configs.
Its fingerprint is recorded again in `symbolic-array-memory-integration/tool.json`.
The installed stock CLI's architecture-values size failure is preserved;
no check, threshold, old config or recording is altered to pass it. The new
facade also passes the stock CLI gate. The root lockfile is checked with
`--locked`, independently of the gate's crate-local lockfile warning.

Preservation: The 852-artifact implementation baseline and exact source archive
are retained. Only the approved source/signature plumbing, local workspace
member/lock entry and current checkpoint/glossary/map/hand-off documentation
change among old artifacts. All prior package records, recordings, generated
bindings, original adapters and historical reports remain identical; the
new generated bindings and initial recording are independently fingerprinted.
The final audit saves the complete approved delta and selected native source
size/error evidence.

Consequences: Claim is complete; stop after this one implementation unit.
The adapter map is 21/21 with no stale originals; this is not whole-library
equivalence. Finite acyclic, normal-allocation, fixed numeric addresses without
preexisting LEA remain the accepted boundary. Effective-address construction,
symbolic-index instruction effects, engine memory copy/removal, native-only
area overloads, taint, callbacks, ARM execution, solver/LLVM and cutover need
later characterization and approval. No next unit is claimed.

## ADR-039: Implement ARM effective-address and symbolic-index memory unit

Status: accepted; one-unit implementation checkpoint complete (2026-11-22).

Context: The user continued from ADR-038 and approved implementation of the
bounded wave 3a direct LEA and symbolic array-read unit. The native planning
evidence and its eight frozen bridge cases remain historical inputs; no prior
recording was rewritten.

Decision: Add the `symbolic_address.py` verification adapter and port direct
`MemoryAccess::initLeaAst` base/index/scale/displacement construction to the
shared typed AST. Retain the optional LEA node and initialize the numeric
address from its evaluation. Reuse symbolic register variables so live
base/index updates change retained LEA nodes and concrete parent state; the
stored numeric address is not implicitly recalculated. Extend fixed-address
`MEMORY_ARRAY` reads to use the LEA as the
symbolic load index when `SYMBOLIZE_LOAD` is enabled, and collapse that index
to a concrete bitvector when it is disabled. Keep the adapter verification-only;
do not add a production instruction dispatcher.

The implementation preserves 32-bit ARM32 and 64-bit AArch64 LEA widths,
base/index/scale/displacement evaluation, retained AST references, concrete
register synchronization and array-mode load shape. Decoder-specific shifts
and extensions, symbolic stores, writeback, implicit instruction effects,
`ONLY_ON_SYMBOLIZED`, and instruction dispatch remain separate units.

Evidence: [Implementation checkpoint](symbolic-address-integration/README.md)
and [validation](symbolic-address-integration/validation.json) record 219/219
new exact cases, 30,221/30,221 retained cases, eighteen 12/12 gates, four
shadow modes with zero mismatches, 551 workspace tests and the binding-free
ARM32/AArch64 typed consumer. The bridge benchmark measures about 14,637 ns
native versus 6,472 ns Rust per case (2.26x on the recorded run); it includes
the Python/JSON/PyO3 transport and is not a typed-core throughput claim.

Consequences: Claim `codex-symbolic-address-2026-11-22` is complete. The
adapter map is 22/22 with no stale originals. The implementation is not
whole-library equivalence: full ARM dispatch, symbolic branches/path behavior,
engine copy/removal, memory-area overloads, taint, callbacks, solver/LLVM and
unified cutover require later characterization and approval. Stop at this
checkpoint before starting another implementation unit.

## ADR-040: Characterize symbolic memory expression removal

Native planning is complete (2026-11-22). The continuation following ADR-039
selects memory expression removal as the next bounded wave 3a unit.

The proposed Rust port follows the native ID check and erases byte mappings
using the expression's current memory origin. It preserves retained AST
owners, array-mode reads and the mode-dependent aligned cache. Engine
copy, register expression removal and area overloads each have separate
contracts.

The native corpus covers both ARM architectures with 24 scenarios run ten
times each, 80 observation rows per pass, and 30,817 exact retained cases.
The new adapter has one bridgeable export. Claim
`codex-symbolic-memory-removal-plan-2026-11-22` is complete and the Rust
implementation awaits approval.
[Plan](symbolic-memory-removal-plan.md) ·
[Validation](symbolic-memory-removal-planning/validation.json)

## ADR-041: Implement ARM symbolic memory expression removal

The user approved the ADR-040 scope. The shared registry now removes a
memory expression by ID and erases byte mappings at its current origin.
It reuses the byte erasure step of concretization, including the
mode-aware aligned cache handling. In array mode the current array
continues to serve reads after removal. Existing AST references retain
their expression handles.

The implementation checkpoint and verification results are in
[symbolic-memory-removal-unit](symbolic-memory-removal-unit/README.md).
The adapter matches the original observation strings, including the exact
missing-ID error, with the approved corpus. Register removal was characterized
under ADR-042 and implemented separately under ADR-043; engine copy/assignment
and the remaining native area overloads remain separate units.

## ADR-042: Characterize ARM symbolic register expression removal

Status: native planning complete (2026-11-22); implementation approved and
completed under ADR-043.

Context: ADR-041 completes the memory branch of native expression removal.
Register removal has a separate state contract because it clears a parent
register cell rather than a memory range. The existing AST foundation already
owns the register table, expression IDs, parent aliases and concrete ARM
register boundary.

Decision: Freeze the ARM32/AArch64 native behavior before changing the Rust
registry. The observer records live removal, replacement, mutable origin,
unassigned volatile expressions, repeated removal, AArch64 subregister views,
and colliding IDs from another engine. Preserve the source's ID-based lookup
and the state consequences visible in those cases. Limit a later
implementation to register removal; engine copy/assignment, memory-area
overloads, taint, callbacks and instruction execution remain separate units.

Evidence: [Native plan](symbolic-register-removal-plan.md) and
[validation](symbolic-register-removal-planning/validation.json) contain 13
scenarios, ten identical runs each, 36 observation rows per run, eight invalid
requests, and fingerprints for the pinned native source and binary.

Consequences: Claim `codex-symbolic-register-removal-plan-2026-11-22` completes
the native planning checkpoint. The Rust implementation is recorded under
ADR-043.

## ADR-043: Implement ARM symbolic register expression removal

The user approved the ADR-042 boundary. `SymbolicRegistry` now removes a
register expression by registered ID, clears the parent cell named by the
handle's current origin, and removes the ID. Concrete register state and
retained AST references remain live. The operation preserves native ID-based
behavior for stale, replaced and cross-registry handles; the adapter routes
volatile expressions through the existing volatile API.

The binding-free implementation is covered by typed ARM32 and AArch64 tests,
including mutable origins, replacement, repeat removal, `w0`/`x0` views and
colliding IDs. The PyO3 adapter matches 224/224 recorded cases. All 23 retained
adapters match 31,063/31,063 cases; 16 affected gates pass. All four shadow
modes pass, and locked workspace fmt/check/clippy/tests/release pass with 555
tests. The bridge-inclusive benchmark measured 6.14x on the recorded run.

Consequences: Claim `codex-symbolic-register-removal-2026-11-22` completes this
unit. Engine copy/assignment, memory-area overloads, taint, callbacks and
instruction execution remain separate. Stop at this implementation checkpoint.
[Plan](symbolic-register-removal-plan.md) ·
[Checkpoint](symbolic-register-removal-unit/README.md) ·
[Validation](symbolic-register-removal-unit/validation.json)

## ADR-044: Characterize ARM SymbolicEngine copy and assignment

Status: native planning complete (2026-11-22); approved implementation completed under ADR-045.

Context: The user's rust-anything continuation after ADR-043 starts the next
bounded wave 3a plan. Registry-only copy behavior was covered under ADR-032/033,
but the engine now also owns register, byte-memory, aligned-cache and array
state. Those owners require native copy/assignment characterization before
extending the Rust contract.

Decision: Freeze the callback-free ARM32/AArch64 native behavior and propose
one coupled copy/assignment unit on the existing shared graph. Native copy
construction copies independent containers while sharing their live objects,
modes, AST context and borrowed CPU. Native assignment adopts the source's
counters, registries, register/memory containers and inherited path state,
but omits `memoryArray`, preserving the destination root. The proposal adds
an explicit typed assignment method, keeps clone as copy construction and
updates the existing verification dispatcher. ADR-034's CPU-explicit core
boundary remains in force; no raw CPU pointer is proposed.

Evidence: The pinned native observer covers 31 scenarios, ten identical runs
each, 251 observation rows and 973 independent assertions per pass, twelve
invalid requests and three exact lookup errors. It checks shared identities,
independent containers/counters, expired weak entries, source-engine release,
AArch64 aliases, paths, modes/context adoption, both directions of ARM-target
assignment and three empty/populated array combinations. Public reads verify
that a preserved destination array can disagree with the newly copied byte
table and registry, even when numeric IDs collide. No intentional behavior
difference is accepted. All 24 existing adapters replay 31,287/31,287 exact
native cases and 31,287/31,287 exact Rust cases. All 1,556 preexisting baseline
files and 39 source-lock entries retain their hashes.

Consequences: Claim `codex-symbolic-engine-copy-plan-2026-11-22` completes the
native planning checkpoint only. No bridge, recording regeneration or Rust
implementation was started. Obtain approval of the concrete unit and its
native array-assignment behavior before implementation. Native memory-area
overloads, taint, callbacks, instruction execution, solvers and LLVM remain
separate. Cross-target assignment with a populated old array is outside this
bounded proposal. A later implementation is complete only after its new gate,
retained checks and workspace checks pass.
[Plan](symbolic-engine-copy-plan.md) ·
[Native checkpoint](symbolic-engine-copy-planning/README.md) ·
[Validation](symbolic-engine-copy-planning/validation.json)

## ADR-045: Implement ARM SymbolicEngine copy construction and assignment

Status: completed (2026-11-22), following the user's explicit approval of
ADR-044 and its single implementation unit.

Decision: Retain derived `SymbolicRegistry::clone()` for copy construction.
Add `assign_from()` on the same binding-free registry, copying source paths,
modes, AST context, counters, weak registries and strong register/byte/aligned
owners while preserving the receiving array root. The verification dispatcher
now calls this method and aliases its CPU owner to the source. The typed core
continues to take explicit CPU arguments under ADR-034; no borrowed CPU
pointer or second engine model is introduced. Self-assignment uses a safe
snapshot. Verification snapshots retain only weak handles.

Native compatibility: The adapter preserves source-engine destruction,
independent counters and container cleanup, shared mutable metadata and path
ASTs, AArch64 aliases, mode/context adoption, byte/aligned owners and all three
empty/populated array-assignment combinations. Equal numeric expression IDs
remain distinct from allocation identity. No known difference or tolerance is
introduced. The new fixture also exposed the preexisting global register-table
capacity of 1,349: the pinned native ARM CPUs return `ID_REG_LAST_ITEM`, 1,436.
Correct the shared constant and its assertion; this reserves the complete
global enum without adding non-ARM register access or execution.

Evidence: Generate the PyO3 bridge and record all 254 cases before production
edits. The new adapter matches 254/254; all 24 retained adapters freshly replay
31,287/31,287 cases in native code and Rust. All 25 reference adapters pass
12/12 gate checks. Each of old, shadow, new and original-override modes
matches 254/254 with zero mismatches. Locked workspace formatting, check,
Clippy, all 575 tests and release build pass. Eight new binding-free tests
exercise both CPUs, copy/assignment, aliases, byte/aligned owners, lifetime,
mode/context/explicit CPU adoption and over-20,000-level STORE/REFERENCE
histories on 256 KiB. A separate dispatcher test checks retained array identity,
colliding registry IDs, CPU alias adoption and self-assignment with the real
register observer enabled. The bridge-inclusive benchmark measures 34,745 ns
native versus 17,349 ns Rust per recorded case, 2.00x; this is not an ARM
instruction-execution or typed-core performance claim.

Preservation: The implementation baseline hashes 1,573 files and archives exact
before-images of the ten approved existing paths, including prior uncommitted
work. All other 1,563 files, including earlier recordings/generated bridges
and the frozen ADR-044 evidence, retain their hashes. All 39 source-lock
entries and the pinned native source/binary remain unchanged.

Consequences: Claim `codex-symbolic-engine-copy-2026-11-22` completes this unit.
Stop at the implementation checkpoint. Remaining native memory-area overloads,
taint, callbacks, instruction execution, solvers and LLVM remain separate.
Cross-architecture assignment with a populated old array remains outside this
bounded unit. Keep native CPU owners alive and pass the source CPU after
assignment. Use the implementation verifier; the historical planner deliberately
rejects postimplementation changes to its frozen baseline.
[Implementation](symbolic-engine-copy-unit/README.md) |
[Validation](symbolic-engine-copy-unit/validation.json) |
[Before/after audit](symbolic-engine-copy-integration/README.md) |
[Native plan](symbolic-engine-copy-plan.md)

## ADR-046: Characterize ARM symbolic memory-area overloads

Status: native planning completed (2026-11-22); approved implementation
completed under ADR-047.

Context: The user invoked rust-anything to continue the next unit after the
ADR-045 engine-copy implementation. The handoff identifies native memory-area
overloads before taint/callbacks and instruction execution. The Python binding
does not expose area symbolization, symbolic area reads or arbitrary-length
range queries, so scalar Python workloads cannot directly characterize them.

Decision: Propose one callback-free ARM32/AArch64 unit on the existing
`SymbolicRegistry`: `symbolizeMemory(u64, usize)`,
`getSymbolicMemoryAreaValue(u64, usize)`, `isMemorySymbolized(u64, u32)` and the
explicit array-store flag on byte/access concretization. Use a native observer
linked to the pinned Triton DLL and a thin Python fixture adapter. Reuse the
current graph, modes, MemoryState and actual CPUs. The proposal adds no new
production dependency, second engine model or unsafe CPU ownership.

Native contract: Walk increasing wrapped u64 byte addresses; allocate separate
8-bit variables with empty aliases and full u64 origins. Aligned mode creates
one aligned owner per byte; array mode uses GPR-width indexes and STORE owners.
Zero-length operations allocate nothing. Area reads preserve single-byte
low-u8 semantics, including array cells observed after a mode switch. Retained
old ASTs follow old variables after re-symbolization while current mappings
use new variables. Array STORE history can keep a byte expression symbolized
even after its currently selected value becomes concrete. `array=false`
erases byte mappings without importing physical bytes or changing the root.
The test adapter bounds fixtures at 129 bytes; production lengths remain native
usize/u32. No intentional difference or tolerance change is accepted.

Evidence: 250 native scenarios, ten identical executions each, 1,210 rows and
11,810 independent assertions per corpus pass, plus 22 invalid requests.
Fixtures cover both ARM CPUs, five mode configurations, sparse cells,
re-symbolization, retained reads, explicit flags, stale aligned owners,
empty/non-access lengths and 32/64-bit address boundaries. All 25 existing
adapters freshly replay 31,541/31,541 exact native cases and 31,541/31,541 exact
Rust cases. All 1,590 preexisting baseline artifacts and 39 source-lock entries
retain their hashes; the pinned original source/binary and worktree are
preserved. Analyzer output has one ready PyO3 unit at wave 0 and no keep,
blocked or unknown-fit dependency.

Consequences at planning time: Claim `codex-symbolic-memory-area-plan-2026-11-22`
completed only the native planning checkpoint, before any bridge, new recorded
Rust unit or production implementation. The user subsequently approved the
concrete unit with "開始"; ADR-047 records its implementation and the required
exact diff, bench, shadow, gate, retained evidence and workspace checks.
Taint, callbacks/reentry, instruction execution, solvers, LLVM and cross-target
assignment of a populated old array remain separate.
[Plan](symbolic-memory-area-plan.md) |
[Native checkpoint](symbolic-memory-area-planning/README.md) |
[Validation](symbolic-memory-area-planning/validation.json)

## ADR-047: Implement ARM symbolic memory-area APIs and array flags

Status: completed (2026-11-22), following the user's "開始" approval of
ADR-046 and its single implementation unit.

Decision: Extend the existing binding-free `SymbolicRegistry` with
`symbolize_memory_area(cpu, address, usize)`,
`symbolic_memory_area_value(cpu, address, usize)`,
`is_memory_range_symbolized(address, u32)`,
`concretize_memory_byte_with_array(cpu, address, bool)` and
`concretize_memory_with_array(cpu, memory, bool)`. Existing access queries and
default concretization delegate to the new methods. Production reuses the
shared graph, modes, MemoryState and ARM CPU cores. The generated PyO3 module
is a characterization adapter only; normal core dependencies remain free of
Python, PyO3, JSON and oracle code.

Native compatibility: Iterate ascending wrapped u64 byte addresses and allocate
one independent 8-bit variable with an empty alias for each symbolized byte.
Keep full u64 variable origins and byte keys while array indexes use CPU GPR
width. Preserve one-byte aligned owners, retained old ASTs after repeated
symbolization, native stale cache behavior and STORE-history symbolization.
Empty operations allocate no root or IDs, area reads preserve low-u8 scalar
semantics, and earlier mutations survive a later CPU failure. The false array
flag erases byte owners without CPU reads or root stores. The adapter's
129-byte bound does not restrict the typed API. No intentional difference or
numeric tolerance is introduced.

Recording: Generate the bridge and record the initial 483 cases before
production edits, including all 272 frozen planning inputs. Final adapter
review found serde_json's representation of integer `-0` differs from Python's
integer decode. Record ten supplemental native cases before fixing the
adapter; preserve all 483 original cases byte for byte. A raw-token fallback
accepts integer `-0`, including escaped field names, while floating zeros
remain invalid. This transport compatibility code and serde_json's raw-value
feature belong only to the verification adapter.

Evidence: The final adapter matches 493/493 cases. The native planning
fixtures replay 250 scenarios ten times each, with 11,810 independent
assertions and 22 invalid requests; ten supplemental numeric inputs also
replay ten times each. All 25 retained adapters are rebuilt and freshly replay
31,541/31,541 native cases and 31,541/31,541 Rust cases. Nineteen affected
gates pass 12/12. Old, shadow, new and original-override modes each match all
493 cases with zero mismatches. Seven binding-free consumer tests cover both
real ARM CPUs, 257-byte ranges, retained variables, explicit flags, mode
transitions, instrumented read failures/no-read behavior and an area-generated
array history over 20,000 levels on 256 KiB.

Validation: Locked workspace formatting, check, Clippy with warnings denied,
all 585 tests and release build pass. The final 493-case bridge-inclusive
benchmark measures 835,113.66 ns native versus 703,333.87 ns Rust, 1.19x.
The earlier 483-case run measured 503,502.82 ns versus 512,362.69 ns, 0.98x,
with Rust slightly slower. Keep both reports: these fixture, serialization
and bridge measurements do not establish stable typed-core or instruction
execution acceleration.

Preservation: The baseline hashes 1,612 preexisting files, including prior
uncommitted work; exact before-images of the eight approved existing paths
are archived. All other 1,604 files, prior recordings/generated wrappers,
frozen ADR-046 artifacts and 39 source-lock entries retain their hashes.
The pinned Triton source checkout and native binaries remain unchanged.

Consequences: Claim `codex-symbolic-memory-area-2026-11-22` completes this unit.
Stop at this implementation checkpoint. Taint, callbacks/reentry, instruction
execution, solvers, LLVM and cross-target assignment with a populated old
array remain separate. Use the implementation verifier for current evidence;
the historical planner intentionally rejects its postimplementation delta.
[Implementation](symbolic-memory-area-unit/README.md) |
[Validation](symbolic-memory-area-unit/validation.json) |
[Before/after audit](symbolic-memory-area-integration/README.md) |
[Native plan](symbolic-memory-area-plan.md)

## ADR-048: Characterize direct ARM TaintEngine operations

Status: native planning complete (2026-11-22). Implemented under ADR-049.

Context. After the ADR-047 symbolic memory checkpoint, the user asked to
continue with rust-anything. Wave 3b is ready for direct taint operations now
that the shared registry exposes memory byte owners and ARM register metadata.

Proposal. Port the ARM32/AArch64 engine's parent-register and byte-memory
sets, pointer-aware access queries, setters and propagation in a single
callback-free unit. Use the same modes as the symbolic registry and update
current byte expression handles in place. Keep native width and overlap
rules, and preserve the native false return and expression flag reset for
union with an immediate or untainted register. The frozen
[plan](taint-engine-plan.md) describes the typed boundary and required checks.

Evidence. Claim `codex-taint-engine-plan-2026-11-22` covers the pinned native
observer and 442 scenarios, ten identical runs per scenario, 5,822
independent assertions per run and 21 invalid requests. All 26 existing
adapters replay 32,034 exact cases in native code and Rust. The 1,694 prior
files outside the four documentation updates and 39 source-lock entries
retain their hashes. [Validation](taint-engine-planning/validation.json)

Next checkpoint. Obtain approval of the concrete unit before generating the
bridge or editing the Rust core. Engine copy and assignment, Context with
callbacks, and instruction execution have separate contracts.

## ADR-049: Implement the direct ARM TaintEngine

Status. Implemented (2026-11-22), claim `codex-taint-engine-2026-11-22`.

The user approved the ADR-048 unit with “開始”. The production type uses the
shared mode handle and stores parent register IDs and full u64 byte addresses.
The caller supplies the current registry for propagation and the CPU for
parent register enumeration. Propagation updates existing expression handles
after the byte pass, preserving source and destination widths, live overlap,
and the native return values. [Implementation](taint-engine-unit/README.md)

The verification bridge recorded 674 cases before Rust edits, including all
463 frozen native inputs. The unit matches 674/674 cases and passes 12/12
gate checks. The 26 retained adapters match all 32,034 cases in native code
and Rust. All twenty affected gates and four shadow modes pass. The locked
workspace checks include 589 tests. The bridge benchmark measured a 2.60×
speedup. The preservation audit confirms the hashes of 1,708 prior files
and 39 source-lock entries. [Validation](taint-engine-unit/validation.json)

The next units cover engine copy and dependency ownership, Context callback
reentry, and ARM instruction execution.

## ADR-050: Characterize TaintEngine copy and dependency assignment

Status: native planning complete (2026-11-22), claim
`codex-taint-engine-copy-plan-2026-11-22`. The user approved the proposed unit
with "是"; implementation is recorded under ADR-051.

Context: The user invoked rust-anything to continue after ADR-049. The direct
ARM taint implementation leaves copy/dependency ownership and Context callbacks
as separate boundaries. This checkpoint proposes only the callback-free
copy/assignment unit on the existing binding-free TaintEngine.

Native contract: Copy construction shares source modes and borrows the source
symbolic engine and CPU, while copying both taint sets independently. Assignment
adopts source modes and the symbolic pointer but retains the destination CPU
reference. Public register-object identity verifies this distinction with two
CPUs of the same architecture; cross-architecture enumeration reports the
receiving CPU's invalid-register error. Both physical CPUs stay unchanged.
Later propagation follows current source-registry byte owners, including their
replacement, while the destination registry and old retained owners stay
independent. Preserve the native union return/flag quirk from ADR-049. Native
borrowed dependencies remain alive; no dangling-pointer behavior is specified.

Proposal: Add Clone and explicit assign_from for existing core modes/sets.
Retain ADR-049's explicit CPU and registry arguments: the caller supplies the
source registry after either operation, source CPU after construction and
receiving CPU after assignment. The verification harness tracks those owners
without raw pointers or a second production engine. Record the 205 frozen
inputs before production changes, then build/diff/bench/shadow/gate the new
unit, replay all retained evidence and run locked workspace checks.
[Plan](taint-engine-copy-plan.md)

Evidence: All 180 native scenarios run ten times identically, producing 1,500
observation rows and 13,564 independent assertions per pass, plus 25 stable
malformed requests. All 27 retained adapters freshly match 32,708 native cases
and 32,708 Rust cases. The planning baseline preserves 1,733 prior artifacts
outside four documentation changes and archives exact before-images of those
four. All 39 source-lock entries and pinned source/DLL/worktree remain intact.
No production Rust, bridge or new recorded unit is part of this checkpoint.
[Native checkpoint](taint-engine-copy-planning/README.md) |
[Validation](taint-engine-copy-planning/validation.json)

Consequences: Review the concrete single unit before implementation under the
rust-anything approval checkpoint. Context ownership/callback reentry, IR and
ARM execution, solvers and LLVM remain separate. Use this checkpoint's verifier;
earlier implementation evidence remains preserved as its historical baseline.

## ADR-051: Implement TaintEngine copy and assignment

Status: implemented (2026-11-22), claim
`codex-taint-engine-copy-2026-11-22`. The user's "是" approved ADR-050's
concrete plan and this single unit.

Decision: Derive `Clone` and add `assign_from` on the existing binding-free
`TaintEngine`. Copy the parent-register and byte-address sets independently,
replace preexisting destination membership and share the source modes.
Retain the established explicit dependency boundary: the caller supplies
the source symbolic registry after either operation, the source CPU after
construction and the receiving CPU after assignment. Do not add raw CPU
pointers, a parallel taint engine, a new Context or a production dependency.

This preserves native CPU-reference assignment, cross-architecture lookup
errors, physical CPU state, current versus retained symbolic byte ownership,
colliding IDs in distinct registries and the existing immediate-union
return/flag behavior. Source taint destruction is supported with its borrowed
CPU and symbolic registry alive. Safe snapshot assignment covers self state.

Evidence: Record 416 native cases before production edits, including all
205 frozen ADR-050 inputs. The new unit matches 416/416 and passes all twelve
pinned source-built gate checks. All 27 retained adapters freshly match
32,708 native cases and 32,708 rebuilt Rust cases. Twenty-one affected gates
pass 12/12; four shadow modes each match 416 calls with zero mismatches.
The 180 native contract scenarios still repeat ten times identically with
13,564 independent assertions per pass and 25 stable invalid requests.
Seven binding-free tests use both real CPUs and two adapter tests cover JSON
integer `-0` and cross-architecture assignment.

Locked offline workspace fmt/check/Clippy, all 597 tests and release build
pass. The benchmark measures 268.81 us native versus 68.45 us Rust per
scenario, 3.93x including the Python bridge, JSON and graph fixture. This
does not measure typed-core copying or ARM instruction execution performance.

Preservation: The implementation baseline hashes 1,755 prior files. All
1,747 outside the eight approved paths remain unchanged; exact before-images
of those eight, old recordings/generated wrappers and all 39 source-lock
entries retain their hashes. The frozen ADR-050 plan and native evidence
stay historical. Use the implementation verifier for this checkpoint;
the old planner intentionally rejects its authorized production delta.
[Implementation](taint-engine-copy-unit/README.md) |
[Validation](taint-engine-copy-unit/validation.json) |
[Preservation](taint-engine-copy-integration/README.md)

Consequences: Stop after this unit. Context ownership/callback reentry and
lifecycle, ARM instruction semantics/IR, solvers and LLVM require their own
characterization and decisions. The finite adapter corpus does not establish
whole-library equivalence or ARM instruction execution coverage.

## ADR-052: Characterize ARM Context and direct concrete callbacks

Native planning is complete under claim `codex-context-callback-plan-2026-11-22`.
The proposed first Context unit owns the existing ARM CPU, modes, AST, registry
and taint state. It supports the four concrete hooks for direct register and
memory access and the lifecycle that controls their ownership.
[Plan](context-callback-plan.md)

The native observer checks callback identity and registration order, suppression
of same-kind reentry, cross-kind dispatch, persistence of suppression after
an error, and architecture clear, reset and reselection. Preserve the
separate write and sync passes. An area write callback error leaves the physical
prefix committed and the symbolic byte entries intact. An array sync read error
leaves the full physical write committed and the completed symbolic prefix
concretized. The array read callback can run independently of the write's
callback flag.

The 210 scenarios and 32 invalid requests run ten times identically. The
verifier checks 2,082 ordered rows against explicit expectations per pass and
matches all 33,124 existing cases in both native and Rust replay. It preserves
1,930 prior files, three documentation before-images and 39 source-lock entries.
The user approved the bounded implementation, recorded under ADR-053.
Symbolic simplification, LEA refresh and ARM instruction execution remain
separate units.
[Validation](context-callback-planning/validation.json)

## ADR-053: Implement ARM Context lifecycle and direct concrete callbacks

The user approved the ADR-052 unit on 2026-11-22. Claim
`codex-context-callback-2026-11-22` adds the binding-free
`ferriton-arm-context-core` target over the existing CPU and symbolic cores.
The typed callback view borrows the owning Context during dispatch and
supports nested concrete access. The view exposes the raw byte write used
by the native CPU accessor. Each callback kind preserves its suppression
state after an error, including across architecture selection and reset.

The CPU helpers share the existing width validation with Context. The
symbolic registry shares the array store and byte erasure with its
callback-free path. The Context reads the concrete byte before borrowing
the registry, so a sync callback sees the finished physical write and the
symbolic updates completed up to that point.

The bridge matches 453 cases recorded before production edits, including
all 242 frozen ADR-052 cases. The pinned gate passes all 12 checks and four
shadow modes each match 453 calls. Three integration tests exercise both
typed CPU cores. The 28 retained adapters match all 33,124 cases in native
and rebuilt Rust replay. Locked workspace formatting, check, Clippy,
600 tests and the release build pass. The bridge benchmark includes Python,
JSON and the observer fixture and averages 129.13 µs native and 7.66 µs
Rust per recorded call, a 16.86× speedup.
[Implementation](context-callback-unit/README.md) |
[Validation](context-callback-unit/validation.json)

Callbacks during other symbolic operations, LEA refresh, symbolic
simplification, callback list and lifecycle mutation during dispatch, and
ARM instruction execution remain separate contracts.

## ADR-054: Characterize Context LEA and memory-read callback refresh

Status: native planning complete (2026-11-23), claim
`codex-context-lea-plan-2026-11-23`. Rust implementation awaits review of
this single concrete unit under the rust-anything checkpoint.

Context: The user requested continuation after ADR-053. The existing direct
callback Context leaves LEA refresh as a separate contract. The source
checkout moved accounts and the sibling Triton gained an AArch64 semantics
commit. The former oracle DLL and Python 3.14 runtime were absent.

Decision: Characterize one extension on the existing binding-free Context
and registry. Preserve Context ignoring its force parameter, the true default
on both native declarations, the explicit engine false path, PC-relative
bases, subtracted indexes and zero-width memory guards. Memory-read dispatch
refreshes an existing LEA after each successful callback while suppression
remains active. Each register read materializes its AST before the next read.
Errors keep their prior LEA/address and the native sticky suppression state.
The proposed mutable read API exposes changes to the caller's memory operand.
[Concrete plan](context-lea-plan.md)

Evidence: The native observer checks 216 scenarios, four valid transport
variations and 40 malformed requests ten times each against independent
ordered expectations. All 29 retained adapters match all 33,577 unchanged
cases in both native code and Rust. The workspace passes 600 tests, formatting,
Clippy with warnings denied and a locked offline build. No production Rust,
new bridge, benchmark or new gated port is part of this checkpoint.
[Validation](context-lea-planning/validation.json)

Reproduction: Rebuild against an isolated worktree at the original pinned
commit with Capstone 5.0.7 and isolated Python 3.14.6. Python 3.12 produces
incompatible fromhex error text. Run old native generators on isolated LF
copies so their frozen source-hash checks still execute. After verifying
the source commit, 39 source-lock entries and rebuilt DLL fingerprints,
rebind obsolete binary-only hash assertions in process-local adapter copies.
Retain all source fingerprint checks and recorded outputs. Map isolated
relocated manifest copies with the originally recorded LF/CRLF distinction.
All old artifacts stay unchanged, including 2,077 prior files and exact
before-images of the four documentation updates.

Consequences: The single implementation reuses the existing typed CPU,
AST, registry, callback lists and suppression state, with no new production
crate or parallel engine. Decoded decorators and segments, other symbolic
callbacks, simplification, callback list/lifecycle mutation during dispatch
and ARM instruction execution retain their separate contracts. Stop at this
planning checkpoint and review the concrete plan before generating a bridge.

## ADR-055: Implement Context LEA and memory-read callback refresh

Status: implemented (2026-11-23), claim `codex-context-lea-2026-11-23`.
The user's "是" approved the concrete ADR-054 unit.

Decision: Extend the existing binding-free Context and symbolic registry.
`SymbolicRegistry::init_lea_ast` uses the engine's true force default;
`init_lea_ast_with_force` exposes explicit false. Context's `init_lea_ast`
ignores its accepted force argument, and `init_lea_ast_engine` provides the
explicit engine boundary. The common reader builds the base AST before
reading the index, supports PC-relative bases and subtracted indexes, and
skips operands narrower than eight bits. It publishes a new LEA and then
the address only after successful reads and AST construction.

`ArmContext::read_memory_with_lea` exposes operand mutation. After each
successful memory-read callback it refreshes an existing LEA while memory
suppression remains active, before the next hook and physical read.
The immutable read API shares this path using a clone. The callback view
exposes initialization and mutable reads through its owner. Callback and
refresh errors retain the native suppression state, and a failed refresh
retains the old operand. The registry accepts each already-read concrete
value without borrowing itself across callback reentry. Existing symbolic
owners, alias projections and retained graph behavior are reused.

Evidence: The new bridge matches all 471 cases recorded before production
edits, including the 260 frozen ADR-054 observations. Independent native
expectations still reproduce ten times per request. All four shadow modes
match 471 calls each with zero mismatches. The 29 retained adapters match
all 33,577 cases in native and freshly built Rust; all thirty gates pass
12/12. Three binding-free tests exercise both CPUs. Locked offline workspace
check, Clippy with warnings denied, 604 tests and release compilation pass,
along with formatting. The observer benchmark measures 81.26 us native and
7.39 us Rust per call, a 10.99x speedup with the bridge included; the tool's
verdict is "Ship it: every function is faster in Rust, call included."
This measures Python/JSON/fixture work, not typed LEA construction alone or
ARM instruction execution.
[Implementation](context-lea-unit/README.md) |
[Validation](context-lea-unit/validation.json)

Preservation: The implementation baseline checks 2,095 unchanged files and
exact before-images of eight approved paths. Frozen planner evidence and
historical cases remain intact. The generated manifest's only post-record
addition is the source list for native size accounting, checked against
its archived original bytes. A source-pinned rust-anything 3.3.0 patch counts
those sources and rebinds relocated roots in memory; it disables no check.
Historical gates run on isolated workspace copies, with recorded LF/CRLF
references. The source pin, 39 source-lock entries and rebuilt DLL fingerprint
remain checked before process-local replacement of obsolete binary pins.
[Audit](context-lea-integration/README.md)

Consequences: No new production crate, dependency, unsafe code or parallel
engine is introduced. Decoded decorators and segments, other symbolic
callbacks, simplification, callback-list/lifecycle mutation during dispatch
and ARM instruction execution remain separate contracts. Stop at this
implementation checkpoint before starting another unit.


## ADR-056: Characterize decorated ARM register and immediate ASTs

Status: native planning complete (2026-11-23), claim
`codex-operand-ast-plan-2026-11-23`. Implementation awaits review of the
single concrete unit under rust-anything.

Context: The user requested continuation after ADR-055. The shared operand
metadata and AST factories already exist, while symbolic register ASTs
currently omit shift, extension and vector decorations. Their additional
register reads must respect the existing Context callback ownership boundary.

Decision: Propose one bounded extension of the existing symbolic registry
and binding-free ARM Context. Preserve extension > shift > vector priority,
source-node construction before extra callbacks, low-eight-bit register
counts, RRX carry lookup, mode-sensitive ROR retention, stored extension
amounts, unsigned vector indexing and the native VAS size table. Immediate
ASTs use only shift metadata. Route decorated LEA base/index consumers
through the same register path while retaining ADR-055 publication and
force behavior. No new production crate or dependency is needed.
[Concrete plan](operand-ast-plan.md) | [Research](research/operand-ast-contracts.md)

Evidence: Two native observers check 4,744 scenarios and four valid transport
variations, plus 169 malformed requests, ten times identically. Independent
integer/state expectations check 6,933 semantic rows per pass; 13,656 exact
printer rows are retained without duplicating the existing printer model.
The supplement preserves the original frozen observer and covers nonzero
decoder inputs, count/carry callback self-mutation and 96 mode combinations.
All thirty retained adapters freshly match all 34,048 unchanged cases in
native and rebuilt Rust replay. Workspace formatting, locked offline check,
Clippy with warnings denied, 604 tests, debug builds and release build pass.
The plan preserves 2,177 preexisting files, three exact documentation
before-images and all 39 source-lock entries. No production Rust or new
bridge changed; no new diff, gate or benchmark is claimed.
[Validation](operand-ast-planning/validation.json)

Consequences: Review and approve this concrete unit before bridge generation
or implementation. Keep existing bindings as characterization transports;
typed production behavior stays in the shared cores. Decoded helper results
are not instruction execution: some ARM32 shift instructions have separate
undecorated operands, and a zero-VAS lane operand remains full-width here.
Segment addition, instruction read-effect overloads, other symbolic callbacks,
simplification, callback-list/lifecycle mutation and ARM execution remain
separate contracts. Consuming a property after catching a failed setter is
outside this bounded input domain. Solver and LLVM choices remain open.

## ADR-057: Implement decorated ARM operand AST construction

Status: implemented (2026-11-23), claim `codex-operand-ast-2026-11-23` completed.

Context: The user explicitly approved implementation of ADR-056's single concrete unit.

Decision: Follow [the approved plan](operand-ast-plan.md), retaining the pinned native reference and every frozen recording. Extend existing binding-free cores, add one characterization bridge, and stop after the unit's complete implementation checkpoint.

Evidence: All 4,917 cases recorded before production edits match exactly,
including every frozen ADR-056 input and printer string. Native/model checks
still repeat ten times identically. Four shadow modes each match 4,917 calls
with zero mismatches. The new gate and all thirty retained gates pass 12/12;
all 34,048 old cases freshly match in native and Rust. Eight new binding-free
tests cover both real CPUs and two observer tests cover transport/error rules.
Locked offline workspace checks, Clippy with warnings denied, 614 tests,
debug module builds and release compilation pass. The observer benchmark
measures 173.93 us native and 21.07 us Rust, 8.26x including the bridge,
JSON, fixture setup and printing; the tool recommends shipping. This measures
the characterization fixture, not ARM instruction execution.
[Implementation](operand-ast-unit/CHECKPOINT.md) |
[Validation](operand-ast-unit/validation.json).

Preservation: The baseline checks 2,201 unchanged files and eight exact
approved before-images, retaining preexisting dirty ADR-055 work, all old
recordings, frozen ADR-056 artifacts and 39 source-lock entries. Both native
observer DLLs retain their fingerprints. The generated manifest adds only
the adapter and both native fixtures as size sources. The audited scoped
rust-anything 3.3.0 tool preserves every gate check. Historical gates run on
isolated copies with byte-matched references and recorded line endings.
[Audit](operand-ast-integration/AUDIT.md).

Consequences: The existing binding-free graph/registry and Context own the
implementation, with no new production crate, dependency, parallel graph
or unsafe code. The raw source projection finishes before count/carry callbacks;
LEA reuses the complete decorated path and publishes only after success.
This completes the approved unit. Stop here before starting another unit;
source activation and subsequent units require their own user instructions.
All ADR-056 exclusions and the open solver/LLVM decisions remain in force.

## ADR-058: Characterize instruction-aware ARM operand AST reads

Status: native planning complete (2026-11-23), claim
`codex-instruction-read-plan-2026-11-23`. Historical native evidence remains
frozen; the user approved implementation under ADR-059.

Context: The user requested continuation after ADR-057. Decorated AST
builders, concrete callbacks, symbolic memory and instruction effect sets
already exist, while their instruction-aware read integration is missing.

Decision: Propose one bounded extension of the existing binding-free registry
and ARM Context. Factor an already-read memory projection preserving the
pre-callback address/size, refreshed operand/LEA and actual concrete value.
Publish completed register/immediate ASTs as inputs; publish memory loads
before sequential valid segment/base/index reads. Reuse existing effect-set
identity, operand metadata, callback ownership and sticky suppression.
Expose native memory/wrapper mutation through mutable typed entry points.
No production crate, dependency, alternate graph or unsafe code is needed.
[Concrete plan](instruction-read-plan.md) |
[Research](research/instruction-read-contracts.md).

Evidence: Two source-pinned native fixtures check 1,124 scenarios and four
valid transport variants, plus 175 malformed requests, ten times identically.
Independent models check 6,263 semantic rows per pass and retain 3,366 exact
printer rows. The separate supplement preserves the initial binary/source
and covers mixed memory after refresh, prepopulated instruction state,
returned-node membership, foreign implicit IDs and refresh failures.
The combined corpus has 1,303 frozen recordable inputs.
All 31 retained adapters freshly match all 38,965 cases in native and Rust.
Workspace formatting, locked offline check, Clippy with warnings denied,
614 tests, debug-module builds and release compilation pass.
[Validation](instruction-read-planning/validation.json).

Preservation: The baseline retains 2,284 prior files and three exact
documentation before-images, including existing dirty work and all old
recordings, generated wrappers and frozen plans, plus 39 source-lock entries.
Production Rust and Cargo manifests remain unchanged. Fresh workspace,
retained native/Rust replay and measured-map results are in the validation
report. No new bridge, diff, gate or benchmark is claimed at this stage.

Consequences: Review and approve this single concrete unit before bridge
generation or implementation. The finite adapter corpus does not establish
complete public API coverage. Keep ADR-029's portable equivalent-key
membership boundary; do not invent allocator-dependent pointer tie order.
Segment address arithmetic, instruction execution/IR, expression-creation
and write-effect overloads, other symbolic callbacks, simplification and
callback-list/lifecycle mutation during dispatch remain separate contracts.
Invalid wrapper tags are not publicly constructible and remain outside
the typed domain. Solver and LLVM decisions remain open.

## ADR-059: Implement instruction-aware ARM operand AST reads

Status: implemented (2026-11-23), claim `codex-instruction-read-2026-11-23`.

Context: The user explicitly approved Rust implementation and gate validation of [ADR-058's concrete plan](instruction-read-plan.md).

Decision: Extend the existing binding-free cores and add one characterization bridge. Preserve the old-address memory projection, mutable operands, sequential effect publication, node identity, partial failures and sticky callback suppression. Preserve all frozen planning evidence and stop at this implementation checkpoint.

Consequences: All ADR-058 boundaries remain in effect; no source activation, new production dependency or instruction execution is authorized by this unit.

Evidence: [Implementation checkpoint](instruction-read-unit/CHECKPOINT.md),
[validation](instruction-read-unit/validation.json) and
[preservation audit](instruction-read-integration/AUDIT.md). The new bridge
matches all 1,514 cases captured before production edits, including the 1,303
frozen planned inputs. Both unchanged native observers repeat 1,124 scenarios
ten times identically; independent models check 6,263 semantic rows/pass and
retain 3,366 exact printer rows. Four shadow modes each match 1,514 calls with
zero mismatches. All 32 gates pass 12/12, all 38,965 retained native/Rust cases
match, and locked offline workspace checks, Clippy, 623 tests and release
compilation pass. The fixture/bridge benchmark is 203.48 us native versus
76.70 us Rust, 2.65x; it does not measure instruction execution.

Preservation: 2,314 prior files, eight exact approved before-images and all
39 source-lock entries remain intact. Existing dirty ADR-055/057 changes,
the ADR-058 plan, observers, expected outputs, old wrappers and reports are
preserved. The scoped gate tool is unchanged. The workspace lockfile adds
only the characterization bridge. Seven new typed core tests use both actual
ARM CPUs; production adds no crate, dependency, alternate evaluator or unsafe
ownership. Thin Context forwards reuse existing registry snapshots, callback-free
seeding and memory-variable synchronization; expression pointer equality
supports exact shared-owner observation.

This completes the approved unit. Stop here before planning another unit;
source activation and subsequent work require their own user instructions.
All ADR-058 exclusions and the open solver/LLVM decisions remain in effect.


## ADR-060: Characterize instruction-associated register and volatile creation

Status: native planning complete (2026-11-23), claim
`codex-instruction-expression-plan-2026-11-23`.

Context: The user requested rust-anything continuation after ADR-059.
Instruction inputs, register insertion/assignment, expression allocation and
concrete callbacks exist; direct register/volatile creation does not yet
integrate their instruction write/attachment effects. The native memory creation
path has an additional contract and can remain a separate cohesive unit.

Decision: Propose one bounded extension of the existing binding-free registry,
ARM Context and scoped callback view: direct register/volatile creation plus
live-ID instruction attachment. Preserve canonical parent metadata, CPU-ID flag
classification, native fixed custom byte/word placement, assignment zero
extension, weak registry ownership, raw callback synchronization, late metadata,
partial failures, taint and exact shared-owner append/return behavior. New
callback-safe Context methods use a standard shared instruction target with
brief fallible borrows; direct callback-free registry methods accept a mutable
instruction. Existing APIs and symbolization behavior remain available.
[Concrete plan](instruction-expression-plan.md) |
[Primary-source research](research/instruction-write-contracts.md).

Evidence: Two source-pinned observers check 784 scenarios ten times identically.
The separate supplement preserves the initial source, binary, model and corpus.
The combined facade preserves all 794 initial inputs and adds 216 supplemental
inputs, for 1,010 frozen cases. Independent models check 23,653 invariants over
8,274 semantic observation rows per pass and preserve 6,018 exact printer rows.
All 32 retained adapters freshly match all 40,479 cases in native and Rust.
Workspace formatting, locked offline all-target check, Clippy with warnings
denied, 623 tests, debug-module builds and release compilation pass.
[Validation](instruction-expression-planning/validation.json).

Preservation: The new baseline checks 2,400 prior files, three exact
documentation before-images and all 39 source-lock entries, retaining existing
dirty ADR-055/057/059 work and every earlier checkpoint. Production Rust, Cargo
manifests/lockfile, original native sources, old observers, wrappers and
recordings remain unchanged. The current measured map includes verified prior
diff receipts for byte-matched ports; the full retained replay is fresh.
No new bridge, Rust diff, gate or benchmark is claimed at this planning stage.

Consequences: Review and approve this single concrete unit before generating
a bridge or changing production code. The finite corpus does not establish
complete public API equivalence. Memory creation and wrapper dispatch remain
a later unit, as do segment arithmetic, simplification/other symbolic callbacks,
callback-list/lifecycle mutation during dispatch and instruction execution/IR.
Native null optimized roots, empty attachment-vector tail dereferences,
ID-counter wraparound and inconsistent private state remain outside the valid
domain. Safe public custom register metadata is explicitly covered. ADR-029's
portable equivalent-key membership boundary and open solver/LLVM decisions
remain in effect. Stop at this concrete planning checkpoint.

## ADR-061: Implement instruction-associated register and volatile creation

Status: accepted and implemented (2026-11-23), claim
`codex-instruction-expression-2026-11-23`.

Context: The user explicitly approved the [ADR-060 concrete plan](instruction-expression-plan.md).

Decision: Extend the existing binding-free registry and ARM Context with this
one register/volatile creation and instruction attachment unit. Use canonical
CPU parent/flag metadata, native fixed byte/word insertion, assignment zero
extension, ordered live-ID attachment and exact shared-owner return semantics.
Callback-safe shared instruction APIs dispatch raw writes before publication,
preserving captured values, owner mutation, late metadata and partial failures.
[Implementation](instruction-expression-unit/CHECKPOINT.md) |
[Preservation audit](instruction-expression-integration/AUDIT.md).

All 1,221 new recorded cases match exactly, including all 1,010 frozen inputs.
Both unchanged observers reproduce 784 scenarios ten times each. Independent
models check 23,653 invariant assertions over 8,274 semantic observation rows
per pass; 6,018 three-printer rows retain exact native output. Each of four
shadow modes matches all 1,221 calls with zero mismatches. The new and all 32
retained gates pass 12/12. All 40,479 retained cases freshly match native code
and rebuilt Rust. The measured map contains 33 adapters and 41,700 exact cases.
Workspace formatting, locked offline all-target check, Clippy with warnings
denied, 635 tests, debug modules and release compilation pass.

The bridge-inclusive fixture benchmark is 139.22 us native versus 16.96 us Rust, 8.21x.
It measures serialized characterization calls, including transport and printing;
it does not measure ARM instruction execution or general application speed.
Tool verdict: Ship it: every function is faster in Rust, call included.

Preservation: 2,433 prior files and eight exact approved before-images retain
all dirty work and frozen plans, observers, recordings and old verifier sources.
All 39 source-lock entries and generated bindings remain preserved. The root
manifest/lockfile add only the new verification bridge; old package entries
and production dependencies remain unchanged. No unsafe or alternate evaluator
was introduced. [Validation](instruction-expression-unit/validation.json).

Consequences: Stop at this unit's implementation checkpoint. No source
activation or next unit was performed. Memory creation/wrapper dispatch,
segment arithmetic, simplification/other symbolic callbacks, callback-list or
lifecycle changes during dispatch, ARM execution/IR, solver and LLVM remain
separate. All ADR-060 native undefined-behavior and ADR-029 pointer-order
boundaries remain in force. Caller-held instruction borrow conflicts and empty
attachment tails return explicit Rust errors. Finite witnesses and fixture
benchmarking do not establish complete public API or application equivalence.

## ADR-062: Characterize instruction-associated memory creation and operand dispatch

Status: native planning complete (2026-11-23), claim
`codex-instruction-memory-write-plan-2026-11-23`.

Context: The user requested rust-anything continuation after ADR-061. Direct
register/volatile creation and ordered attachment are implemented. Memory
creation adds byte/array ownership, optional aligned allocation, implicit
reads, a pre-callback store effect and a final original-store expression. The
OperandWrapper dispatcher can now be completed as the same bounded unit.

Decision: Propose direct memory creation and complete operand dispatch in the
existing binding-free registry, ARM Context and scoped callback view. Reuse
register creation for the register branch and preserve immediate rejection.
Retain native width validation timing, descending byte allocation, lazy array
history, aligned attachment exclusions, live symbolic-store indexes, exact
effect nodes, captured raw writes, shared aliases and partial failures.
Context uses ADR-061's shared instruction target with brief fallible borrows;
callbacks run without registry, CPU, AST or instruction borrows.
[Concrete plan](instruction-memory-write-plan.md) |
[Primary-source research](research/instruction-memory-write-contracts.md).

Evidence: The source-pinned observer repeats 1,276 scenarios ten times
identically. The finite model checks 126,198 independent assertions over
73,662 semantic rows per pass and retains 45,720 exact printer rows. There
are 1,430 frozen inputs, including four valid transport variants and 150
malformed requests. ADR-029's already accepted equivalent-key membership
boundary stabilizes pointer-tied store observations by old/current input
identity, checking both members and values rather than allocator addresses.
The observer, model, observations and frozen inputs are linked in the
[validation report](instruction-memory-write-planning/validation.json).
The 33 retained adapters freshly match all 41,700 cases in native code and
rebuilt Rust. Workspace formatting, locked offline all-target check, Clippy
with warnings denied, 635 tests, debug modules and release compilation pass.
The regenerated adapter map carries verified historical diff receipts for
byte-matched ports, alongside the fresh native/Rust replay.

Preservation: The baseline retains 2,516 prior files and three exact
documentation before-images, including existing dirty work and all ADR-061
implementation/planning evidence. All 39 source-lock entries and pinned native
library fingerprints remain checked. Production Rust, Cargo manifests and
lockfile, old observers, model sources, wrappers, recordings and verifier
sources are unchanged. No new bridge, Rust diff, gate, source activation or
benchmark is claimed at this planning stage.

Consequences: Review and approve this concrete single unit before bridge
generation or production implementation. Include safe public custom memory
metadata and width errors; preserve source-defined failure stages rather than
copying assignment's early width guard. Keep arbitrary external operand mutation
during callbacks, callback-list/lifecycle mutation, simplification/other symbolic
callbacks, segment arithmetic and ARM instruction execution/IR separate.
Native null dereferences, empty-vector undefined behavior, ID wraparound and
inconsistent private states remain excluded. ADR-029's pointer-order boundary
and open solver/LLVM capability decisions remain in effect. Stop at this
planning checkpoint; finite witnesses do not prove complete API equivalence.

## ADR-063: Implement instruction memory creation and complete operand dispatch

Status: accepted and implemented (2026-11-23), claim
`codex-instruction-memory-write-2026-11-23`.

Context: The user approved the [ADR-062 concrete plan](instruction-memory-write-plan.md).

Decision: Extend the existing binding-free registry, ARM Context and scoped
callback view with shared descending byte/array preparation, aligned exclusions,
sequential implicit reads, exact store publication, captured raw writes, final
original-store allocation and live-ID attachment. Complete OperandWrapper
dispatch by reusing this memory path and ADR-061 register creation. Preserve
native immediate/default-register errors and missing-engine precedence.
Callbacks retain shared instruction access, nested allocations, owner/source
mutation, current metadata, taint and partial failure state.

Implementation detail: Existing scalar CPU traits only represented standard
byte widths. Add `MemoryState::write_concrete_memory_operand` so both real ARM
CPUs can validate public bit metadata independently of physical byte size.
This supports three-byte and non-byte-aligned public ranges while retaining
late validation and captured-value writes. Existing scalar APIs remain
available; no production crate/dependency, alternate evaluator or unsafe code
was added. [Implementation](instruction-memory-write-unit/CHECKPOINT.md) |
[Preservation audit](instruction-memory-write-integration/AUDIT.md).

All 1,641 new cases match exactly, including all 1,430 frozen inputs.
Four shadow modes each match 1,641 calls with zero mismatches; the new and
all 33 retained gates pass 12/12. All 41,700 retained cases freshly match
native code and rebuilt Rust. The measured map contains 34 adapters and
43,341 exact cases. Workspace formatting, locked offline all-target check,
Clippy with warnings denied, 647 tests, debug modules and release build pass.

The bridge-inclusive fixture benchmark is 456.11 us native versus 200.85 us Rust, 2.27x.
It measures serialized characterization calls, transport and printing; it
does not measure ARM instruction execution or whole-application speed.
Tool verdict: Ship it: every function is faster in Rust, call included.

The unchanged native observer repeats 1,276 scenarios ten times. Its finite
model checks 126,198 independent assertions across 73,662 semantic rows per
pass, with 45,720 exact printer rows. Only explicit model assertions are
independently derived; printers and other observed fields remain native
regression evidence. No recording, known-difference exception or tolerance was
changed. [Validation](instruction-memory-write-unit/validation.json).

Preservation: 2,575 prior files and twelve exact before-images preserve the
initial 2,587-file boundary, dirty work, native plans, observers, recordings,
generated bindings and old verifiers. Four scalar-boundary sources were
archived against their initial hashes before editing without rebaselining.
All 39 source-lock entries remain checked. The workspace/lockfile add only
the new verification package; prior dependency entries and production
dependency manifests remain unchanged.

Consequences: Stop at this implementation checkpoint. Source activation,
segment arithmetic, simplification/other symbolic callbacks, callback-list or
lifecycle mutation during dispatch, arbitrary external operand mutation,
ARM execution/IR, solver and LLVM remain separate. ADR-062's native undefined
behavior exclusions and ADR-029's equivalent-key pointer-order boundary remain
in force. Rust instruction borrow conflicts return explicit errors. Finite
witnesses and fixture timing do not prove complete API/application equivalence.

## ADR-064: Characterize direct solver-free AST simplification and symbolic dispatch

Status: native planning complete (2026-11-23), claim
`codex-symbolic-simplification-plan-2026-11-23`.

Context: The user requested rust-anything continuation after ADR-063. The
existing graph and scoped concrete callbacks support a bounded direct
simplification unit. Automatic native expression allocation reserves IDs before
arbitrary callbacks and spans many creation paths, requiring a separate staged
integration plan.

Decision: Propose direct solver-free AST simplify and explicit symbolic callback
dispatch in the existing binding-free core, ArmContext and scoped view. Reuse
checked node mutation and parent/cache propagation. Preserve ordered returned
owners, breadth-first edge occurrences without deduplication, root/child width
boundaries, reference ownership, partial failures and bounded unsuppressed
nesting. Include callback setup/removal outside dispatch. Keep current expression
construction explicitly callback-free in this unit.
[Concrete plan](symbolic-simplification-plan.md) |
[Research](research/symbolic-simplification-contracts.md).

Evidence: The source-pinned observer repeats 400 scenarios ten times identically.
There are 554 frozen inputs, including four valid transport variants and 150
malformed requests. The independent finite DAG model and invariant checks
compare 33,678 modeled fields/assertions across 7,414 non-printer rows per pass;
1,014 exact printer rows and unchecked cache/edge fields remain native regression
evidence. A summary-only error-label/message correction retains its before-image;
inputs, expected outputs and fixture/model sources remain unchanged.
[Validation](symbolic-simplification-planning/validation.json).
All 34 retained adapters freshly pass 43,341 native/Rust cases. Workspace format,
locked offline all-target check, Clippy with warnings denied, 647 tests, debug
modules and release build pass. The regenerated measured map verifies historical
diff receipts for byte-matched current ports; retained native/Rust replay is fresh.

Preservation: Of 2,671 prior files, 2,668 remain byte-matched in place and three
changed documentation files have exact before-images. Existing dirty work, all
39 source-lock entries, production Rust, Cargo manifests/lockfile, native source,
old observers, models, wrappers, recordings and verifier sources are preserved.
No new bridge, Rust diff, gate, source activation or benchmark is claimed.

Consequences: Review this concrete single-unit plan before bridge generation
or production implementation. Arbitrary callback-driven graph edits beyond
returned replacements need separately frozen witnesses. Automatic allocation
hooks, callback-list/lifecycle mutation during dispatch, BasicBlock simplification,
segment arithmetic, ARM execution/IR and solver/LLVM remain separate. Native
undefined behavior, cyclic graphs and nonterminating callback recursion remain
excluded; ADR-029's pointer-order boundary stays in force. Finite witnesses do
not prove complete public API equivalence. Stop at this planning checkpoint.

## ADR-065: Implement direct solver-free AST simplification and symbolic dispatch

Status: accepted and implemented (2026-11-23), claim
`codex-symbolic-simplification-2026-11-23`.

Context: The user approved the [ADR-064 concrete plan](symbolic-simplification-plan.md)
and requested implementation. The existing binding-free graph, registry and
scoped callback view support this bounded direct-call unit.

Decision: Add the public `simplify_ast_with` FIFO worklist and callback-free
`SymbolicRegistry::simplify`. Extend `ArmContext` and `CallbackContext` with
direct `simplify` and root-only `process_ast_callbacks`; add ordered
AST-returning callbacks through `CallbackKind::SymbolicSimplification`.
Preserve returned-owner chains, root replacement, shared edge-occurrence visits
without deduplication, zero-width child filtering, logical children and
reference boundaries. Reuse checked child mutation and native parent/cache
propagation, including partial mutation and error order. Symbolic callbacks
have no concrete-kind suppression, support bounded reentry and run again after
errors. No graph, registry, CPU, instruction or callback-list borrow crosses
user callbacks.

Explicit dispatch accepts optional owners, validates its kind only when any
callback exists and requires no configured architecture. Direct Context
simplify checks symbolic configuration before null-root validation. Callback
null returns fail immediately. Existing expression allocation stays explicitly
callback-free; direct simplification consumes no expression IDs. Automatic
allocation hooks require separate ID reservation and staged-publication work.
[Implementation](symbolic-simplification-unit/CHECKPOINT.md) |
[Preservation audit](symbolic-simplification-integration/AUDIT.md).

Evidence: All 765 new recorded cases match exactly, including all 554 frozen
inputs. Each of four shadow modes reproduces every case with zero mismatches.
The new and all 34 retained gates pass 12/12. All 43,341 retained cases freshly
match native code and rebuilt Rust. The measured map contains 35 adapters and
44,106 exact cases. Workspace formatting, locked offline all-target check,
Clippy with warnings denied, 660 tests, debug modules and release compilation
pass. Eleven binding-free integration tests and two bridge tests cover both
ARM CPUs, callback management/nesting, ownership, partial failures and a
20,000-level walk/release on a 256 KiB thread stack.

The bridge-inclusive fixture benchmark is 133.80 us native versus 44.48 us Rust,
3.01x. It measures serialized fixture calls, context setup, transport and
printing; it does not measure ARM execution or whole-application speed.
Tool verdict: Ship it: every function is faster in Rust, call included.

The unchanged observer repeats 400 native scenarios ten times identically.
Its finite model checks 33,678 explicit invariants/modeled fields per pass,
with 7,414 non-printer observation rows and 1,014 exact printer rows. Only the
model's asserted fields are independently derived; cache hashes, levels,
parent counts and other unchecked fields remain native regression evidence.
No recording, tolerance or known-difference waiver was changed.
[Validation](symbolic-simplification-unit/validation.json).

Preservation: Of the initial 2,743 files, 2,734 stay byte-matched in place and
nine have exact before-images. The baseline was not refreshed. The ninth
archived source is the retained concrete-only callback helper: adding the
fifth enum variant requires two exhaustive-match compatibility arms, while its
parser, recorded domain and cases remain unchanged. All 39 source-lock entries,
frozen native plans, generated wrappers, recordings, historical verifiers and
existing dirty work remain preserved. The root workspace/lockfile add only
this verification bridge; production dependencies are unchanged. No production
crate, alternate evaluator or unsafe code was added.

Consequences: Downstream exhaustive Rust matches over `CallbackKind` must
handle the new variant. Stop at this implementation checkpoint. No source
activation or subsequent unit was performed. Automatic expression allocation
callbacks, arbitrary callback-driven graph edits beyond returned replacements,
callback-list/lifecycle mutation during dispatch, BasicBlock simplification,
segment arithmetic, ARM execution/IR and solver/LLVM remain separate. Native
undefined behavior, cyclic graphs, nonterminating recursion and ADR-029's
pointer-order exclusions remain in force. Finite witnesses and fixture timing
do not prove complete public API/application equivalence.

## ADR-066: Plan staged automatic symbolic-expression allocation and volatile attachment

Status: native planning complete (2026-11-23), claim
`codex-symbolic-allocation-plan-2026-11-23`.

Context: ADR-065 intentionally leaves expression allocation callback-free.
Native allocation reserves an ID before simplification, invokes arbitrary
symbolic callbacks, and publishes a weak owner only after success. The
instruction volatile path sweeps every live ID from its starting counter and
can attach nested owners more than once. Existing Rust allocation holds a
mutable registry borrow across the whole operation, so enabling callbacks
requires a separate staged ownership boundary.

Decision: Propose one bounded unit for callback-aware staging of public
`Context::newSymbolicExpression` and
`createSymbolicVolatileExpression`. Preserve reserve-before-callback,
publish-after-success, optimization extension recursion, missing-ID lookup,
consumed IDs on failure, nested monotonic IDs, weak cleanup, current
instruction metadata write-back and duplicate ascending attachment. Keep
registry seeding and implicit register, memory, array, aligned and
concretization creation callback-free until separately planned. Solver, LLVM,
BasicBlock and ARM execution remain outside this unit.

Evidence: The source-pinned observer covers both ARM architectures, both
public paths, nine modes and two pre-existing-ID states. It repeats 72 valid
scenarios ten times (720 deterministic native calls), freezes 114 transport
cases including 42 malformed requests, and independently checks the stated
ID, publication, failure, weak-owner and attachment invariants. The plan is
at [symbolic-allocation-plan.md](symbolic-allocation-plan.md), research at
[research/symbolic-allocation-contracts.md](research/symbolic-allocation-contracts.md),
and validation at [symbolic-allocation-planning/validation.json](symbolic-allocation-planning/validation.json).

Consequences: Review and approve this concrete first slice before bridge
generation or production edits. Register/memory/array/aligned/concretization
hooks, callback-list lifecycle mutation, allocation failure, ID wraparound,
native null dereferences, empty instruction attachment and inconsistent
private graph state remain excluded. Finite witnesses do not establish
complete public API equivalence. No source activation, diff, gate or
benchmark is claimed.

## ADR-067: Implement callback-safe symbolic allocation

Status: approved and implemented (2026-11-23), claim
`codex-symbolic-allocation-2026-11-23`.

Context: The user approved ADR-066's bounded implementation scope. The bridge,
recorded cases and native source evidence were already frozen before this
implementation.

Decision: Add registry reservation/publication staging and use it for public
generic volatile expression creation. Run symbolic callbacks after reserving
the outer ID, publish only after success, and retain successful nested state
when an outer callback fails. Route instruction volatile creation through the
same callback-aware path, then attach every live expression found in ascending
ID order, preserving duplicate nested attachments and callback-updated
instruction metadata. Keep registry seed and implicit register, memory, array,
aligned and concretization creation callback-free.

Evidence: The new adapter matches 325/325 cases and all four shadow modes
replay 325 calls without mismatches. All 35 retained adapters match 44,106
cases. Nine related gates and the new unit gate pass; the new gate passes
12/12 checks with native observer source included in size accounting. Workspace
format, all-target check, warnings-denied Clippy, 666 tests and release build
pass. The bridge-inclusive scenario benchmark measured 81.25x. See
[validation](symbolic-allocation-integration/validation.json),
[checkpoint](symbolic-allocation-unit/IMPLEMENTATION_STATUS.md) and
[audit](symbolic-allocation-integration/AUDIT.md).

Consequences: No source binding is activated and no next unit is started.
Register seeding and implicit symbolic allocation hooks remain separate work.

## ADR-068: Plan callback-aware instruction register allocation

Status: native planning complete (2026-11-23), claim
`codex-register-allocation-plan-2026-11-23`.

Context: The user requested rust-anything continuation after ADR-067. Public
generic and instruction volatile allocation now have callback-safe staging,
while instruction register creation still uses callback-free allocation.
Register symbolization additionally reserves variable IDs and publishes
variable values before expression callbacks, so it needs its own later plan.

Decision: Propose one bounded unit: instruction-associated register allocation
and the existing OperandWrapper register route, reusing staged allocation
for the REGISTER owner and optimization-extension auxiliaries. Preserve the
counter snapshot before implicit insertion reads, reserve-before-callback,
publish-after-success, canonical assignment metadata, owner installation
before raw-write callbacks, captured physical values, original written-effect
identity and ascending live-ID attachment with duplicates and actual-tail
return. No production dependency is needed. Keep standalone callback-free
registry helpers, symbolization and other implicit allocation paths separate.
[Plan](register-allocation-plan.md) |
[Primary-source research](research/register-allocation-contracts.md).

Evidence: The source-pinned observer covers 1,080 scenarios, each with a
baseline and ten deterministic comparisons. Four valid transport variants
and 66 malformed requests bring the frozen corpus to 1,150 inputs. The
finite model checks 32,876 explicit assertions over 22,968 observation rows
per pass; all 540 direct/wrapper pairs agree. Intermediate AST traversal and
unchecked fields remain native regression evidence. ADR-029's existing
equivalent-register pointer-order boundary is preserved without changing
membership or values. All 36 retained adapters freshly match 44,431 cases
in native code and rebuilt Rust. Workspace format, locked offline all-target
check, warnings-denied Clippy, 666 tests and release build pass.
[Validation](register-allocation-planning/validation.json) |
[Measured map](register-allocation-planning/PORT_MAP.md).

Preservation: The initial 3,634-file boundary remains byte-matched in 3,631
files and three archived documentation before-images. All 39 source-lock
entries and native source/binary identities are checked. Production Rust,
Cargo manifests/lockfile, previous plans, recordings, generated bindings and
verifiers are unchanged. The isolated map uses copied manifests/sources and
retains original recording pins. No new Rust bridge, diff, gate, benchmark
or source activation is claimed.

Consequences: Stop for approval of this concrete unit before bridge generation
or production implementation. Register symbolization, memory/array/aligned/
concretization allocation, callback-list/Context lifecycle mutation,
BasicBlock simplification, segment arithmetic, ARM execution/IR, solver and
LLVM remain separate. Native allocation failure, ID wraparound, optimized
null dereferences, inconsistent private state, cyclic graphs, nonterminating
callback recursion and empty instruction-vector tail remain excluded. Finite
witnesses do not establish complete public API equivalence.

## ADR-069: Implement callback-aware instruction register allocation

Status: accepted and implemented (2026-11-23), claim
`codex-register-allocation-2026-11-23`.

Context: The user approved the [ADR-068 concrete plan](register-allocation-plan.md).
The existing staged allocator, canonical insertion, raw-write continuation and
live-ID attachment provide the required ownership boundaries.

Decision: Route instruction-associated REGISTER allocation and extension
auxiliaries through `new_expression_with_callbacks`; share this path with
the scoped view and OperandWrapper register dispatch. Keep the ID snapshot
before insertion reads and reacquire canonical parent metadata after callbacks.
Drop the insertion temporary before assignment to match the native lifetime:
otherwise write callbacks replacing the owner root incorrectly retain unused
auxiliary expressions and attach them. Preserve reserve-before-callback,
publish-after-success, consumed IDs, nested state, partial errors, captured
physical values, original input identity and actual-tail attachment behavior.
Callback-free registry helpers, seeding and other implicit allocation paths
remain outside the unit.

Evidence: All 1,361 new cases match, including all 1,150 frozen inputs. The
source-aware gate passes 12/12, counting both the Python facade and unchanged
native C++ observer for size accounting. Four shadow modes each match all
cases with zero mismatches. All 36 retained adapters freshly match 44,431
native/Rust cases. The measured map has 37 adapters and 45,792 cases.
Workspace format, locked offline all-target check, warnings-denied Clippy,
676 tests, debug and release builds pass. Eight binding-free integration
tests and two bridge tests cover the new behavior. The unchanged observer
repeats 1,080 scenarios ten times with 32,876 explicit independent assertions
per pass; six supplemental native scenarios repeat ten times and check 52
independently specified rows per pass. Unchecked fields remain native
regression evidence. The fixture/bridge benchmark is 167.98 us native versus
18.53 us Rust, 9.07x; it does not measure ARM execution or application speed.
[Checkpoint](register-allocation-unit/CHECKPOINT.md) |
[Validation](register-allocation-integration/validation.json) |
[Audit](register-allocation-integration/AUDIT.md).

Preservation: The initial 3,703-file dirty boundary remains byte-matched in
3,697 files plus six exact approved before-images. All 39 source-lock entries,
native checkout/binary identities, frozen plans, old recordings, generated
wrappers and historical verifiers remain checked. Cargo adds only the new
verification bridge package; prior packages and production dependencies are
unchanged. No recording, known-difference waiver or float tolerance changed.

Consequences: Stop at this implementation checkpoint. No source binding is
activated and no next unit is started. Register symbolization and other
implicit allocation paths, callback-list/Context lifecycle mutation,
BasicBlock simplification, segment arithmetic, ARM execution/IR and solver/
LLVM remain separate. Native allocation failure, ID wraparound, optimized
null dereferences, inconsistent private state, cyclic graphs, nonterminating
callback recursion and empty native instruction-vector tails remain excluded.
Rust instruction borrow errors are explicit and retain preceding effects.
ADR-029's pointer-order boundary remains in force. Finite witnesses do not
establish complete public API/application equivalence.

## ADR-070: Plan callback-aware register symbolization

Status: native planning complete (2026-11-23), claim
`codex-register-symbolization-plan-2026-11-23`.

Context: The user requested rust-anything continuation after ADR-069. Native
register symbolization weak-publishes a variable, inserts it into the parent
with preservation reads, synchronizes its value through a first raw write,
then allocates an expression and assigns it through a second raw write.
The existing Context only exposes callback-free symbolization seeding.

Decision: Propose one bounded unit adding callback-aware
`ArmContext::symbolize_register` and scoped `CallbackContext::symbolize_register`.
Return the existing VariableHandle and keep callback-free seed/registry APIs
unchanged. Reuse existing graph, registry, insertion reader, staged expression
allocator and raw-write continuation with no new production dependency.
Preserve immediate variable publication, captured concrete values, both raw
writes, canonical metadata, independent variable/expression counter effects,
partial failures, nested state and concrete callback suppression. The
insertion root survives both writes until function exit; a returned variable
can outlive its AST value. This direct Context API adds no implicit
instruction effects or attachment sweep.
[Plan](register-symbolization-plan.md) |
[Research](research/register-symbolization-contracts.md).

Evidence: The source-pinned observer covers 1,368 native scenarios, each with
a baseline and ten deterministic comparisons. Four valid JSON variants and
76 invalid requests yield 1,448 frozen inputs. The finite model checks 74,992
explicit independent assertions across 28,928 rows per pass, covering
publication stages, ID consumption, values, canonical writes, selected weak
lifetimes, nested state and failure/suppression timing. Intermediate AST
traversal and unchecked fields remain native regression evidence. All 37
retained adapters freshly match 45,792 native/Rust cases. Workspace fmt,
locked offline all-target check, warnings-denied Clippy, 676 tests and release
build pass; the measured map retains all recording source pins.
[Validation](register-symbolization-planning/validation.json) |
[Measured map](register-symbolization-planning/PORT_MAP.md).

Preservation: The initial 3,743-file boundary remains byte-matched in 3,740
files and three exact documentation before-images. All 39 source-lock entries,
researched native sources and binary identities are checked. Production Rust,
Cargo files, historical plans, recordings, generated wrappers, old verifiers
and existing dirty work are unchanged. No new Rust bridge, diff, gate,
benchmark, known-difference waiver or source activation is claimed.

Consequences: Stop for approval of this concrete unit before bridge generation
or production edits. Memory symbolization, memory/array/aligned/concretization
allocation, callback-list/Context lifecycle mutation, BasicBlock simplification,
segment arithmetic, ARM execution/IR and solver/LLVM remain separate. Native
allocation failure, ID wraparound, invalid private state or invalidated raw
references, unsupported forged metadata beyond the stated fixtures, cyclic
graphs and nonterminating callback recursion stay excluded. Existing Rust
borrow conflicts remain explicit errors. Finite witnesses do not establish
complete public API/application equivalence.

## ADR-071: Implement callback-aware register symbolization

Status: approved and implemented (2026-11-23), claim
`codex-register-symbolization-2026-11-23`.

Context: The user approved the [ADR-070 concrete plan](register-symbolization-plan.md).
The frozen observer and 1,448 native inputs define this bounded unit's
characterization evidence.

Decision: Add callback-aware `symbolize_register` to ArmContext and scoped
CallbackContext, returning the existing outer VariableHandle. Publish its
weak registry entry before preservation reads; preserve its zero AST value
at those reads and select the current parent owner after callbacks. Validate
and update the captured concrete value before the first raw canonical-origin
write. Reserve/publish the REGISTER expression through the staged allocator,
install its canonical parent owner, and perform the second raw write with a
captured value. Keep the insertion root through both writes and return;
expire its variable-node argument after insertion. Preserve nested state,
consumed variable/expression IDs, partial failures, suppression and weak
AST/value errors. Share the raw-write continuation with instruction register
allocation and retain the separate callback-free seeding APIs. The short
shared value-update seam reports caller-held mutable variable borrows as an
explicit Rust error; no native borrow-equivalence claim is made.

Evidence: All 1,659 new cases match exactly, including all 1,448 frozen inputs.
Gate passes 12/12 with both facade and unchanged native observer included in
source-size accounting. Four shadow modes each reproduce all cases with zero
mismatches. All 37 retained adapters freshly match 45,792 native/Rust cases;
the measured map contains 38 adapters and 47,451 cases. Workspace fmt, locked
offline all-target check, warnings-denied Clippy, 690 tests, debug and release
builds pass. Twelve binding-free tests and two bridge tests cover the new
behavior. The unchanged observer repeats 1,368 scenarios ten times and checks
74,992 independent assertions per pass. Six supplementary native scenarios
repeat ten times and check 54 independently specified rows per pass for
owner replacement/removal and temporary lifetime. Unchecked AST traversal
fields remain native regression evidence. The bridge-inclusive fixture
benchmark is 201.91 us native versus 30.92 us Rust, 6.53x; it does not measure
ARM execution or application speed.
[Checkpoint](register-symbolization-unit/CHECKPOINT.md) |
[Validation](register-symbolization-integration/validation.json) |
[Audit](register-symbolization-integration/AUDIT.md).

Preservation: The initial 3,766-file dirty boundary is preserved through 3,759
unchanged artifacts and seven exact approved before-images. All 39 source-lock
entries, 49 researched-source fingerprints, native source/binary identities,
frozen plans, recordings, generated wrappers and historical verifiers remain
checked. Cargo adds only this verification package; production dependencies
are unchanged. No recording, known difference or float tolerance is changed.

Consequences: Stop at this implementation checkpoint. No source binding is
activated and no subsequent unit is started. Direct Context symbolization
adds no implicit instruction effects or attachment sweep. Memory symbolization,
memory/array/aligned/concretization allocation, callback-list/Context lifecycle
mutation, BasicBlock simplification, segment arithmetic, ARM execution/IR and
solver/LLVM remain separate. Native allocation failure, ID wraparound,
unsupported forged metadata beyond the stated fixtures, inconsistent private
state, invalidated raw references, cyclic graphs and unbounded callback
recursion stay excluded. Finite witnesses do not establish complete public
API/application equivalence.

## ADR-072: Plan callback-aware direct memory symbolization

Status: native planning complete (2026-11-24), claim
`codex-memory-symbolization-plan-2026-11-24`.

Context: The user requested rust-anything continuation after ADR-071. Existing
Context memory symbolization is explicitly callback-free. The native direct
operation reads through callbacks, publishes a variable and synchronizes its
captured value once, then allocates optional aligned and descending byte/array
expressions with symbolic callbacks. The initial address/size can differ from
the post-GET mutable operand.

Decision: Propose one bounded unit adding `ArmContext::symbolize_memory` and
scoped `CallbackContext::symbolize_memory`, taking a mutable MemoryAccess and
returning the outer VariableHandle. Include existing bitvector, aligned,
array and combined modes. Preserve snapshot/live-operand differences, one
captured raw write, reserve/publish timing, aligned filtering, lazy arrays,
descending byte installation, independently consumed counters, nested effects,
partial failures and weak lifetimes. Reuse current crates and short registry
continuations with no new production dependency. Keep callback-free seed and
registry APIs; do not borrow internal state across user callbacks. Direct
symbolization creates no instruction effects or attachment sweep.
[Plan](memory-symbolization-plan.md) |
[Research](research/memory-symbolization-contracts.md).

Evidence: The main source-pinned observer covers 3,520 scenarios with a
baseline plus ten deterministic comparisons each. Four valid JSON variants
and 84 malformed requests yield 3,608 frozen inputs. The finite model checks
179,472 explicit independent assertions across 195,200 observation rows per
pass. A separate 256-scenario supplement repeats ten times, covering
ONLY_ON_SYMBOLIZED and actual LEA refresh with 10,992 explicit checks including
determinism. Unchecked AST traversal, projections and weak memberships remain
native regression evidence. Another 32 scenarios, repeated ten times with
736 explicit checks including determinism, freeze callback-supplied array
index widths and later projection failures. All 38 retained adapters freshly match 47,451
native/Rust cases. Workspace fmt, locked offline all-target check,
warnings-denied Clippy, 690 tests and release compilation pass. The measured
map preserves all recording source pins.
[Validation](memory-symbolization-planning/validation.json) |
[Measured map](memory-symbolization-planning/PORT_MAP.md).

Preservation: The initial 3,964-file dirty boundary remains byte-matched in
3,961 files and three exact documentation before-images. All 39 source-lock
entries, 50 researched native sources and native/observer binary identities
are checked. Production Rust, Cargo files, historical plans, recordings,
generated wrappers, previous verifiers and existing dirty work remain
unchanged. No new Rust bridge, diff, gate, benchmark, behavior waiver,
float tolerance or source activation is claimed.

Consequences: Stop for approval before bridge generation or production
implementation. The memory-area overload, other instruction/concretization
allocation hooks, callback-list/mode/Context lifecycle mutation, BasicBlock
simplification, segment arithmetic, ARM execution/IR, solver and LLVM remain
separate. Native allocation failure, counter wraparound, invalidated raw
references, inconsistent private state, unsupported forged metadata, cyclic
graphs and unbounded callback recursion remain excluded. Existing Rust borrow
conflicts remain explicit errors. Finite witnesses do not establish complete
public API or application equivalence.

## ADR-073: Implement callback-aware direct memory symbolization

Status: approved and implemented (2026-11-24), claim
`codex-memory-symbolization-2026-11-24`.

Context: The user approved the [ADR-072 concrete plan](memory-symbolization-plan.md).
Its frozen native observer, 3,608 inputs and two supplemental observers define
this bounded direct single-access operation across bitvector, aligned, array
and combined modes.

Decision: Add `ArmContext::symbolize_memory` and scoped
`CallbackContext::symbolize_memory`, taking a mutable MemoryAccess and
returning the existing outer VariableHandle. Capture address/size before the
callback-aware GET while reading through the live operand after callbacks
and LEA refresh. Immediately weak-publish the variable, validate/update its
captured value and perform one captured raw SET before allocating expressions.
Preserve nested variable mutation without changing that captured physical write.

Use short registry continuations to stage optional aligned ownership, lazy
array initialization and descending byte expressions with u64 address
wraparound. The aligned origin uses the live operand while its cache key
uses the original snapshot; retain ONLY_ON_SYMBOLIZED filtering. Numeric
STORE indices use the current array's index width, initially the GPR width,
and can follow a callback-supplied replacement array. Install array ownership
before origin and byte slots; do not add eager assignment-width validation.
Preserve independently consumed IDs, nested state, suppression, partial
failures and original variable-node/temporary lifetimes. Drop the temporary
array root before symbolic callbacks to match the observed lifetime boundary.

Add `on_memory_read_mut` without changing the existing immutable registration
signature; both use one ordered callback list. Reuse current crates without
new production dependencies. Keep callback-free seed APIs and registry value
synchronization separate. The scoped memory-variable value helper remains
callback-free. Caller-held mutable variable borrows produce an explicit
value-update error; no native borrow-equivalence claim is made. Direct
symbolization creates no instruction effects or attachment sweep.

Evidence: All 3,819 new cases match exactly, including all 3,608 frozen inputs.
The source-aware gate passes 12/12 and four shadow modes reproduce every case
with zero mismatches. Ten binding-free tests and three bridge tests cover the
new behavior, including exact complete rows from all 288 frozen supplemental
scenarios. The unchanged main observer repeats 3,520 scenarios ten times,
checking 179,472 independent assertions over 195,200 rows per pass. The
filtering/LEA and callback-array-width supplements repeat 256 and 32 scenarios
ten times. Only explicit finite-model assertions are independently derived;
unchecked fields remain native regression evidence.

All 38 retained adapters freshly match 47,451 native/Rust cases; the measured
map contains 39 adapters and 51,270 cases. Workspace fmt, locked offline
all-target check, warnings-denied Clippy, 703 tests, debug and release builds
pass. The fixture benchmark including the bridge is 497.46 us native versus
262.98 us Rust, 1.89x. It includes fixture setup, callbacks and serialized
transport and does not measure ARM execution or application speed.
[Checkpoint](memory-symbolization-unit/CHECKPOINT.md) |
[Validation](memory-symbolization-integration/validation.json) |
[Audit](memory-symbolization-integration/AUDIT.md).

Preservation: The initial 4,049-file dirty boundary is preserved through 4,041
unchanged artifacts and eight exact approved before-images. All 39 source-lock
entries, 50 researched native sources, binary identities, frozen plans,
recordings, generated wrappers and historical verifiers remain checked.
Cargo adds only the new verification package; production dependencies remain
unchanged. No recording, known difference or float tolerance is changed.

Consequences: Stop at this implementation checkpoint. No original source
binding is activated and no subsequent unit is started. The memory-area
overload, other instruction/concretization allocation hooks, callback-list/
mode/Context lifecycle mutation, BasicBlock simplification, segment arithmetic,
ARM execution/IR and solver/LLVM remain separate. Native allocation failure,
counter wraparound, invalidated raw references, inconsistent private state,
unsupported forged metadata, cyclic graphs and unbounded callback recursion
retain the preceding exclusions. Finite witnesses do not establish complete
public API or application equivalence.

## ADR-074: Plan callback-aware memory-area symbolization

Status: native planning complete (2026-11-24), claim
`codex-memory-area-symbolization-plan-2026-11-24`.

Context: The user requested rust-anything continuation after ADR-073. The
native C++ area overload checks engine availability, then calls direct
single-byte symbolization in ascending offset order. The Python binding
does not expose this overload. Existing Rust's registry area API is
callback-free and cannot substitute for a Context wrapper.

Decision: Propose `ArmContext::symbolize_memory_area(u64, usize)` and its
scoped CallbackContext counterpart, returning `Result<(), String>`. Reuse
ADR-073's callback-aware direct operation with fresh one-byte operands and
empty aliases. Drop each returned variable before the next iteration.
Preserve engine-error precedence for empty ranges, u64 address wraparound,
live callback effects, nested calls, concrete suppression, independent ID
consumption and first-error prefix state. Do not add eager array-sort or
width validation: a callback replacement may fail at the next byte. Keep
callback-free seeding/registry operations and existing explicit Rust borrow
errors. No new production dependency or instruction effect is needed.
[Plan](memory-area-symbolization-plan.md) |
[Research](research/memory-area-symbolization-contracts.md).

Evidence: The source-pinned observer freezes 2,626 scenarios with ten fresh
deterministic comparisons each. Four valid JSON variants and 99 malformed
requests produce 2,729 future bridge inputs. The finite model checks 323,682
explicit assertions over 392,802 rows per pass; a separate validator checks
640 lifetime assertions across 192 already frozen non-array cases. Unchecked
AST visits, owner roots and weak memberships remain native regression
evidence. The matrix covers both targets, zero/one/three/eight/65-byte and
wrapping ranges, four storage modes, optimization, prior owners, selected
first/middle/last failures, replacements, nested area calls, read operand
mutation and captured SET values. Inherited intra-byte cases remain covered
by ADR-073; add an implementation test for earlier-callback mutation of a
later physical byte, which this corpus does not exercise.

All 39 retained adapters freshly match 51,270 native/Rust cases. Workspace
fmt, locked offline all-target check, warnings-denied Clippy, 703 tests and
release compilation pass. The measured map preserves recording source pins.
[Validation](memory-area-symbolization-planning/validation.json) |
[Measured map](memory-area-symbolization-planning/PORT_MAP.md).

Preservation: The initial 4,149-file dirty boundary remains byte-matched in
4,146 files and three exact documentation before-images. All 39 source-lock
entries, researched source fingerprints, pinned checkout and native DLL
identities remain checked. Production Rust, Cargo files, earlier plans,
recordings, wrappers, historical verifiers and dirty work remain unchanged.
Historical validation documents retain their original hashes. No new Rust
bridge, diff, gate, shadow, benchmark, behavior waiver, float tolerance or
source activation is claimed.

Consequences: Stop for approval before bridge generation or production
implementation. Other instruction/concretization allocation hooks, callback-
list/mode/Context lifecycle mutation, BasicBlock simplification, segment
arithmetic, ARM execution/IR, solver and LLVM remain separate. Retain the
prior exclusions for native allocation failure, ID wraparound, unsupported
forged metadata, inconsistent private state, invalidated raw references,
cyclic graphs and unbounded callback recursion. Finite witnesses do not
establish complete public API or application equivalence.

## ADR-075: Implement callback-aware memory-area symbolization

Status: approved and implemented (2026-11-24), claim
`codex-memory-area-symbolization-2026-11-24`.

Context: The user approved the [ADR-074 plan](memory-area-symbolization-plan.md).
Its unchanged C++ observer and 2,729 frozen inputs define this bounded
native area operation. The direct per-byte prerequisites already exist.

Decision: Add `ArmContext::symbolize_memory_area(u64, usize)` and the scoped
CallbackContext counterpart, returning `Result<(), String>`. Check engine
availability before the zero-length no-op; visit ascending fresh one-byte
operands with empty aliases using ADR-073's callback-aware direct operation.
Release each returned variable before the next read and wrap addresses as
u64 on both targets. Preserve nested state, mutable operands, captured raw
writes, independent IDs, concrete suppression, weak lifetimes and first-error
prefix effects. Do not introduce eager array-sort validation. Keep the
callback-free registry and seeding paths separate. Reuse existing production
crates with no new dependency, instruction effect or attachment sweep.

Evidence: All 2,940 new cases match exactly, including all 2,729 immutable
planning inputs. The source-aware gate passes 12/12 and four generated
shadow modes each replay every case with zero mismatches. The per-unit
original override checks the generated mode selector. Seven binding-free
tests and two bridge tests cover loop boundaries, later-byte callback
mutation, failures, IDs, suppression, nested scoped calls and weak expiry.
The unchanged observer repeats 2,626 scenarios ten times, checking 323,682
independent assertions over 392,802 rows per pass. The unchanged lifetime
validator checks 640 assertions across 192 frozen scenarios. Unchecked fields
remain native regression evidence; the later-byte mutation test is a Rust
witness rather than an additional native scenario.

All 39 retained adapters freshly match 51,270 native/Rust cases. The measured
map contains 40 adapters and 54,210 cases. Workspace fmt, locked offline
all-target check, warnings-denied Clippy, 712 tests, debug and release builds
pass. The bridge-inclusive fixture benchmark is 668.48 us native versus
464.89 us Rust, 1.44x; it does not measure ARM execution or application speed.
[Checkpoint](memory-area-symbolization-unit/CHECKPOINT.md) |
[Validation](memory-area-symbolization-integration/validation.json) |
[Audit](memory-area-symbolization-integration/AUDIT.md).

Preservation: The initial 4,224-file dirty boundary is preserved through
4,217 unchanged artifacts and seven exact approved before-images. All 39
source-lock entries, 51 researched native sources, binary identities, frozen
plans, recordings, generated wrappers and historical verifiers remain
checked. Cargo adds only this verification package; production dependencies
are unchanged. No recording, known difference or float tolerance is changed.
Historical validation reports retain their original document hashes.

Consequences: Stop at this implementation checkpoint. No original source
binding is activated and no subsequent unit is started. Other instruction/
concretization allocation hooks, callback-list/mode/Context lifecycle mutation,
BasicBlock simplification, segment arithmetic, ARM execution/IR and solver/
LLVM remain separate. Native allocation failure, ID wraparound, unsupported
forged metadata, inconsistent private state, invalidated raw references,
cyclic graphs and unbounded callback recursion retain prior exclusions.
Existing Rust borrow conflicts remain explicit errors. Finite witnesses do
not establish complete public API or application equivalence.

## ADR-076: Plan callback-aware instruction memory allocation

Status: native planning complete (2026-11-24), claim
`codex-memory-allocation-plan-2026-11-24`. Production implementation awaits
approval of this concrete unit.

Context: The user requested rust-anything continuation after ADR-075.
Context's existing memory-expression operation allocates through callback-free
registry preparation/finalization while only the intervening concrete paths
dispatch callbacks. The native operation dispatches every aligned, lazy ARRAY,
byte, extension auxiliary and final-original allocation, with observable
ownership, counter and instruction-effect boundaries.

Decision: Propose callback-aware staging for `create_memory_expression`, its
scoped CallbackContext entry and the memory arm of `create_expression`.
Preserve aligned attachment-start reset and exclusion of that phase's nested
IDs; descending byte publication; explicit LEA/GPR offset and array-sort
behavior; segment/base/index reads; original-node store effect; captured raw
physical SET; final-original allocation; live-ID attachment and actual-tail
return. Release interior borrows across callbacks. Preserve partial failures,
consumed IDs, duplicate attachments, nested state and native local lifetimes.
Reuse existing production crates without a new dependency; keep callback-free
registry and explicit seeding APIs separate.
[Plan](memory-allocation-plan.md) |
[Research](research/memory-allocation-contracts.md).

Evidence: A source-pinned native observer freezes 5,120 scenarios, each with
one baseline and ten deterministic comparisons. All 2,560 direct/wrapper
pairs match complete observations. Four valid JSON variants and 108 malformed
requests produce 5,232 future bridge inputs. The finite model checks 129,168
explicit assertions over 375,744 rows per pass. It covers both ARM targets,
one/four/64-byte and wrapping accesses, four storage configurations,
optimization, prior ownership/effects, symbolic inputs, ONLY_ON_SYMBOLIZED,
SYMBOLIZE_STORE, selected allocation-stage replacements/failures, nested
creation, dropped owners, metadata, concrete callbacks and suppression.

Bad LEA width is conditional: a zero constant can take the optimized bvadd
shortcut before width validation. Preserve that result rather than adding an
unconditional check. Focused removal witnesses confirm previous-byte local
expression retention during later allocation and its expiry after final
replacement. Extracted-node and array-cell temporary lifetime requirements
remain source-derived and need focused native/Rust implementation witnesses.
Only explicit model assertions are independently derived; unchecked fields
remain exact regression evidence. Existing ADR-029 store-key pointer-tie
normalization applies; no known difference or float tolerance is introduced.
[Validation](memory-allocation-planning/validation.json) |
[Measured map](memory-allocation-planning/PORT_MAP.md).

All 40 retained adapters are rebuilt and freshly match 54,210 native/Rust
cases. Workspace fmt, locked offline all-target check, warnings-denied
Clippy, 712 tests and release compilation pass. All 39 source-lock entries,
51 researched source fingerprints and native binary identities remain
checked. The isolated map retains every recording source pin.

Preservation: The initial 4,320-file boundary remains byte-matched in 4,317
files and three exact documentation before-images. Production Rust, Cargo
files, historical plans, observers, generated bindings, recordings, source
locks and verifiers remain unchanged. New evidence is written once; old
reports are not resealed. The measured map retains all recording source pins.

Consequences: Stop for approval before bridge generation or implementation.
No new Rust diff, gate, benchmark, shadow or source activation is claimed.
Other concretization allocations, callback-list/mode/Context lifecycle
mutation, BasicBlock simplification, segment arithmetic, ARM execution/IR,
solver and LLVM remain separate. Existing Rust borrow errors remain explicit;
native allocation failure, ID wraparound, unsupported forged metadata,
inconsistent private state, invalidated raw references, cyclic graphs and
unbounded recursion retain prior exclusions. Finite witnesses do not establish
complete public API or application equivalence.

## ADR-077: Implement callback-aware instruction memory allocation

Status: implemented and validated (2026-11-24), claim
`codex-memory-allocation-2026-11-24`. The user approved the ADR-076 plan.

Context: Context memory-expression preparation previously allocated through
the callback-free registry. The approved unit requires every aligned,
lazy ARRAY, byte STORE/bitvector and final-original allocation to dispatch
the existing staged symbolic simplifier without holding interior borrows.

Decision: Use short Context allocation and registry-install operations for
the direct/scoped memory path and wrapper dispatch. Reuse existing crates;
add a pure instruction-store-index helper in AST foundation. Keep callback-free
registry/seeding operations separate. Preserve aligned attachment-start reset
and nested-ID exclusion, descending byte owners, explicit LEA/GPR offsets,
zero-LEA optimization before width validation, sequential implicit reads,
original-node store effects, captured raw SET, final allocation and actual
instruction-tail return. Preserve consumed IDs, successful failure prefixes,
concrete callback suppression and local expression/node ownership.
[Implementation](memory-allocation-unit/CHECKPOINT.md).

Evidence: All 5,443 cases match, including 5,232 frozen inputs; source-aware
gate passes 12/12. Four shadow modes each replay all cases with no mismatches.
The 5,120-scenario native model repeats ten times, checking 129,168 explicit
assertions over 375,744 rows per pass and 2,560 direct/wrapper pairs. Additive
native lifetime research freezes 16 scenarios with ten comparisons each,
244 independently derived complete rows and 1,580 scalar fields per pass.
Rust matches every lifetime row through binding-free public APIs. Seven new
core tests and three verification tests pass. The array witness bounds the
observable callbacks and next root, without distinguishing equivalent owners
in an unobserved callback-free gap. Other unchecked fields remain exact
native regression evidence.

The 64 array write-failure retries extend beyond this unit's failed operation.
Their native automatic concretization tail is reproduced in the verification
fixture using existing raw write/allocation/installation primitives. Production
automatic concretization remains callback-free and is not claimed migrated.

All 40 retained adapters rebuild and match 54,210 native/Rust cases. The
isolated map retains all source pins for 41 adapters and 59,653 cases.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
722 tests, debug and release builds pass. Fixture benchmark: 487.22 us native versus 280.70 us Rust, 1.74x including the bridge.
[Validation](memory-allocation-integration/validation.json) |
[Audit](memory-allocation-integration/AUDIT.md).

Preservation: 4,393 initial files are preserved through 4,386 byte-identical
files and seven exact approved before-images. Existing production dependencies,
frozen planning, recordings, generated wrappers, source locks and old reports
remain unchanged. Cargo adds only the verification package. Native source,
DLL and gate-tool identities remain checked. No behavior waiver or tolerance
change is introduced.

Consequences: Stop at this completed implementation checkpoint. No original
source binding is activated and no subsequent unit is started. Other
concretization allocations, callback-list/mode/Context lifecycle mutation,
BasicBlock simplification, segment arithmetic, ARM execution/IR, solver and
LLVM remain separate. Explicit Rust borrow errors retain their boundary;
native allocation failure, ID wraparound, unsupported forged metadata,
inconsistent private state, invalidated raw references, cyclic graphs and
unbounded callback recursion retain prior exclusions. Finite witnesses do
not establish complete public API or application equivalence.

## ADR-078: Plan callback-aware memory concretization allocation

Status: native planning complete (2026-11-24), claim
`codex-memory-concretization-plan-2026-11-24`. Production implementation
awaits approval of this concrete unit.

Context: The user requested rust-anything continuation after ADR-077.
Instruction memory allocation now dispatches staged callbacks, but Context's
explicit/automatic array concretization still allocates through callback-free
registry code. Its shared GET path also adopts edits to an access operand,
whereas native concretization reads the original address after a temporary
one-byte operand has been exposed to callbacks.

Decision: Propose one shared callback-aware concretization unit for
`ArmContext::concretize_memory`, its scoped CallbackContext counterpart and
`sync_memory`, the tail of memory/byte/area writes. Preserve captured-address
GET with LEA refresh, lazy ARRAY allocation, current-array numeric STORE index
width, `Concretization` allocation, successful array install/origin before
byte-owner erase, reentry, consumed IDs, weak local ownership and failure
prefixes. Outer SET callbacks=false does not disable synchronization callbacks.
Keep the entire physical write pass before sync. No instruction attachment,
ONLY_ON_SYMBOLIZED install filter or new production dependency is introduced.
Standalone callback-free registry operations and seeding stay separate.
[Plan](memory-concretization-plan.md) |
[Primary-source research](research/memory-concretization-contracts.md).

Evidence: A source-pinned observer freezes 7,136 scenarios with a baseline
and ten deterministic comparisons each. All 1,232 native vector/pointer
pairs agree exactly. Four valid transport variants and 110 malformed requests
produce 7,250 future bridge inputs. The finite model checks 155,304 explicit
assertions across 243,404 rows per pass, including physical/read order,
selected failure/owner prefixes, IDs, callback-independent sync, operand edits,
LEA failure and sticky suppression, replacement index truncation and dropped
nested-expression expiry. Unchecked graph visits/states remain exact native
regression evidence. Focused native/Rust captured prior-array/variable lifetime
witnesses remain an implementation requirement. Vector/pointer selectors
compare native overloads; Rust has one slice-based area API. No known-difference
waiver or float tolerance is introduced.
[Validation](memory-concretization-planning/validation.json) |
[Measured map](memory-concretization-planning/PORT_MAP.md).

All 41 retained adapters rebuild and freshly match 59,653 native/Rust cases,
with every recording source pin preserved. Workspace fmt, locked offline
all-target check, warnings-denied Clippy, 722 tests and release compilation
pass. All 39 source-lock entries, 51 researched source fingerprints, pinned
checkout and observer/dependency DLL identities are checked.

Preservation: The initial 4,500-file dirty boundary is preserved through
4,497 unchanged files and three exact documentation before-images. Production
Rust, Cargo files, frozen plans, historical evidence, recordings, generated
bindings and source locks retain their bytes. New evidence rejects changes
on rerun; historical reports retain their original hashes and boundaries.

Consequences: Stop for approval of this concrete unit before bridge generation
or production implementation. No new Rust diff/gate, benchmark, shadow, source
activation or application lift is claimed. Register concretization,
concretize-all API migration, callback-list/mode/Context lifecycle mutation,
BasicBlock simplification, segment arithmetic, ARM execution/IR, solver and
LLVM remain separate. Existing Rust borrow errors remain explicit and outside
native-equivalence claims. Prior exclusions for allocation failure, ID
wraparound, unsupported forged metadata, inconsistent private state,
invalidated raw references, cyclic graphs and unbounded callback recursion
remain. SET const-operand mutation is outside the existing Rust callback API.
Finite witnesses do not establish complete public API or application equivalence.

## ADR-079: Implement callback-aware memory concretization allocation

Status: completed (2026-11-24), claim
`codex-memory-concretization-2026-11-24`.

Context: The user approved the concrete ADR-078 plan with "??". The frozen
observer/model/reference behavior must be preserved while replacing the
callback-free allocation tail in Context.

Decision: Route direct/scoped memory concretization and automatic byte/access/
area write synchronization through Context's staged allocator. Share GET
callback dispatch/LEA refresh with access reads, then read the captured
original byte address through a private seam. Allocate lazy ARRAY only after
GET, use the current array's numeric STORE index width, allocate Concretization
with reserved IDs before callbacks, install array/origin before erasing the
byte owner, and keep the original STORE alive through that byte's callback
boundary. Keep nested success/failure state, weak ownership, consumed IDs,
sticky suppression, scalar replacement behavior, physical-write ordering and
synchronization callbacks despite outer SET callbacks=false. Expose the
registry's existing erase-only operation; keep callback-free registry/seeding
paths and production dependencies unchanged. No original binding is activated.

Evidence: All 7,461 new cases match exactly, including the 7,250 frozen inputs.
The source-aware gate passes 12/12; four generated shadow modes each replay
the complete corpus without mismatches, including checked per-unit original
override. Seven new binding-free integration tests, one full-row lifetime
test and two bridge tests pass. The native observer repeats 7,136 scenarios
ten times with 155,304 explicit assertions over 243,404 rows per pass and
1,232 exact vector/pointer pairs. The additive native lifetime matrix repeats
48 scenarios ten times, checking 520 independently derived complete rows and
3,584 fields per pass; Rust matches every row. It covers discarded STORE
capture, prior-array/variable retention, byte-owner erasure, next-byte/return
expiry and a reachable-chain control. Unasserted graph/state fields remain
native regression evidence; equivalent owners in callback-free gaps are not
distinguished. Vector/pointer selectors compare native overloads against one
Rust slice API. The single possible aligned fixture key is observed through
the public cache-aware reader and seed-root identity.

All 41 retained adapters rebuild and freshly match 59,653 native/Rust cases.
The measured map has 42 adapters and 67,114 cases with unchanged source pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
732 tests, debug and release builds pass. Fixture calls including the bridge
measure 435.74 us native versus 326.85 us Rust, 1.33x; this does not measure
ARM execution or application speed. No known-difference waiver or float
tolerance is introduced.
[Checkpoint](memory-concretization-unit/CHECKPOINT.md) |
[Validation](memory-concretization-integration/validation.json) |
[Audit](memory-concretization-integration/AUDIT.md).

Preservation: The initial 4,574-file dirty boundary is preserved through
4,567 unchanged files and seven exact approved before-images. Frozen plans,
recordings, generated wrappers, historical evidence and source locks retain
their bytes. Cargo adds only the verification package; previous dependency
entries and production dependencies are unchanged. All 39 source-lock entries,
51 researched source fingerprints, pinned checkout, observer/dependency DLL
identities and the retained source-aware gate executable are checked. New
receipts seal the implementation; historical reports are not resealed.

Consequences: Stop at this implementation checkpoint. No subsequent unit or
source activation is started. Register/concretize-all API migration,
callback-list/mode/Context lifecycle mutation, BasicBlock simplification,
segment arithmetic, ARM execution/IR, solver and LLVM remain separate.
SET const-operand mutation remains outside the existing Rust callback API.
Caller-held Rust borrow conflicts remain explicit errors, outside native
borrow-equivalence claims. Prior native-allocation-failure, ID-wraparound,
unsupported-forged-metadata, inconsistent-private-state, invalidated-reference,
cyclic-graph and unbounded-recursion exclusions remain. Finite witnesses do
not establish complete API or application equivalence.

## ADR-080: Plan Context register and all-state concretization controls

Status: native planning complete (2026-11-24), claim
`codex-concretization-controls-plan-2026-11-24`. Production implementation
awaits approval of this concrete unit.

Context: The user requested rust-anything continuation after ADR-079.
The existing registry already implements single-register, all-register and
all-memory clears. Context lacks public/scoped all-controls, and its explicit
register clear reports checkArchitecture instead of native checkSymbolic
when unconfigured. The automatic register-write tail already preserves native
ordering and should remain unchanged.

Decision: Propose one bounded unit exposing `concretize_all_registers` and
`concretize_all_memory` on ArmContext and scoped CallbackContext, and correcting
the explicit register-clear guard. Reuse existing registry operations, without
a new production dependency. Preserve parent-only selection, invalid-parent
no-op, domain isolation, direct array/byte/aligned removal, physical state,
modes, taint, counters, weak ownership and existing callback suppression.
Never implement all-memory as per-byte concretization. Keep concrete writes'
architecture-first check and successful-write-before-parent-clear sequence.
[Plan](concretization-controls-plan.md) |
[Primary-source research](research/concretization-controls-contracts.md).

Evidence: The source-pinned observer freezes 2,163 scenarios, each with a
baseline and ten deterministic comparisons, plus four valid JSON variants
and 70 malformed requests: 2,237 future bridge inputs. The independent finite
model checks all 25,203 complete rows and 246,966 object fields per pass.
Public enum IDs reuse retained ADR-010 metadata. New witnesses cover both
ARM targets, real parent/alias/flag/foreign/default selection, AArch64 vector
alias/zero selection, four storage configurations, repeated controls, direct
and callback entry, exact unconfigured errors, error prefixes, suppression
retries, expression/reference retention and post-release expiry. ARM32 vector/
zero selectors are ordinary r1/r0 controls rather than additional register forms.
All maps are sorted; callback and observation order remain exact.

The new automatic-write witness uses a valid callback-enabled r1 write and
callback-failure retry. Disabled callbacks, oversized input, CPU rejection
and nested symbolization are not newly measured by this matrix. Instruction/
path owners and variable-only retention are not newly measured either; path
preservation is source-derived. No behavior waiver or float tolerance is added.
Finite witnesses do not establish complete API/application equivalence or
distinguish equivalent owners in unobserved intervals.

All 42 retained adapters rebuild and freshly match 67,114 native/Rust cases.
The measured map retains every recording source pin. Workspace fmt, locked
offline all-target check, warnings-denied Clippy, 732 tests and release build
pass. All 39 source-lock entries, 51 researched native sources, pinned checkout,
dependency DLLs and the retained source-aware gate executable are checked.
[Validation](concretization-controls-planning/validation.json) |
[Measured map](concretization-controls-planning/PORT_MAP.md).

Preservation: The initial 4,682-file dirty boundary remains preserved through
4,679 unchanged files and three exact documentation before-images. Production
Rust, Cargo files, frozen plans, recordings, generated bindings, source locks
and historical evidence remain unchanged. The new verifier rebinds retained
replay mechanics in memory to its own output root and preservation boundary;
historical verifiers are not edited and old reports are not resealed.

Consequences: Stop for approval before generating the bridge or implementing
production changes. No new Rust diff/gate, benchmark, shadow, source activation
or application lift is claimed. Callback-list/mode/Context lifecycle mutation,
CPU-state replacement, BasicBlock simplification, segment arithmetic, ARM
execution/IR, solver and LLVM remain separate. Caller-held Rust borrow conflicts
and prior allocation-failure, ID-wraparound, unsupported-metadata/private-state,
invalidated-reference, cyclic-graph and unbounded-recursion exclusions remain.

## ADR-081: Implement Context register and all-state concretization controls

Status: completed (2026-11-24), claim
`codex-concretization-controls-2026-11-24`. The user approved ADR-080 with "開始".

Context: The approved unit requires Context/scoped all-register/all-memory
controls and native symbolic-engine error precedence for explicit register
concretization. Preserve the frozen native observer/model, current registry
algorithms, automatic register writes and earlier dirty work.

Decision: Add both all-controls to ArmContext and scoped CallbackContext,
delegating directly to existing registry operations after checking the symbolic
engine. Correct the single-register explicit guard while preserving valid-
parent-only selection and invalid-parent no-op. All-memory directly drops
array/byte/aligned owners; all-register clears the existing slots. Preserve
physical state, other symbolic domains, modes, taint, counters, weak ownership,
active callback suppression and committed state after outer errors. Keep
automatic register-write ordering and registry implementations unchanged.

The approved fixture needs real taint/mode setup and observations from owning
and scoped views. Add a minimal direct register-taint setter and read-only
scoped taint/mode delegates over existing operations. This small supporting
API addition avoids fabricated state in native/Rust comparison; it does not
introduce new taint semantics or production dependencies. The new PyO3 package
remains a verification adapter over the binding-free cores.
[Checkpoint](concretization-controls-unit/CHECKPOINT.md).

Evidence: All 2,448 cases match exactly, including 2,237 immutable planning
inputs. Source-aware gate passes 12/12. Four shadow modes replay every case
without mismatches, including checked original override. The native matrix
repeats 2,163 scenarios ten times, checking all 25,203 complete source-derived
rows and 246,966 object fields per pass; public enum IDs reuse retained
ADR-010 metadata. Six new binding-free tests and two verification tests pass.
Snapshots read actual public state, using short-lived registry copies for
the sole possible aligned key and next variable ID; no copied owner survives
a control/callback boundary. Source/ownership review found no material defect.

All 42 retained adapters rebuild and freshly match 67,114 native/Rust cases.
The measured map has 43 adapters and 69,562 cases with unchanged recording
source pins. Workspace fmt, locked offline all-target checks, warnings-denied
Clippy, 740 tests, debug and release builds pass. Bridge-inclusive fixture
timing is 309.17 us native versus 108.00 us Rust, 2.86x, with a ship verdict.
This does not measure ARM execution or application speed. No behavior waiver
or float tolerance change is used.
[Validation](concretization-controls-integration/validation.json) |
[Audit](concretization-controls-integration/AUDIT.md).

Preservation: The initial 4,757-file dirty boundary is preserved through 4,751
unchanged files and six exact approved before-images. Frozen planning,
recordings, generated wrappers, source locks and historical evidence retain
their bytes. Cargo adds only this verification package; existing dependency
entries and production manifests remain unchanged. All 39 source-lock entries,
51 native source fingerprints, pinned checkout, observer/dependency DLLs and
the retained source-aware gate executable are checked. Historical reports
and verifiers retain their original preservation boundaries.

Consequences: Stop at this completed unit; no original binding is activated
or next unit started. New native lifetime coverage measures expression/
reference owners, not instruction/path roots or variable-only retention.
The new native automatic-write matrix covers a valid callback-enabled r1
write/failure retry, not disabled callbacks, oversized input, CPU rejection
or nested symbolization. Path preservation remains source-derived. Finite
rows do not establish complete API/application equivalence or distinguish
equivalent owners between observations. Caller-held Rust borrow conflicts
and prior allocation, ID-wraparound, unsupported-metadata/private-state,
invalidated-reference, cyclic-graph and unbounded-recursion exclusions remain.
Callback-list/mode/Context lifecycle mutation, CPU-state replacement,
BasicBlock simplification, segment arithmetic, ARM execution/IR, solver and
LLVM remain separate.

## ADR-082: Plan Context and callback-scoped mode controls

Status: native planning complete (2026-11-24), claim
`codex-callback-mode-plan-2026-11-24`. Production implementation awaits
approval of this concrete unit.

Context: The user requested rust-anything continuation after ADR-081.
The owning Context exposes set_mode, but lacks clear_modes, and the scoped
callback view exposes only mode queries. Native mode controls share the
existing Modes owner and require neither architecture nor symbolic engine.
Research of a potential CPU-state unit also found donor callback-pointer
copying and ARM32 destination Thumb/IT preservation; that larger routing/
lifetime contract remains a separate plan.

Decision: Propose owning clear_modes and scoped set_mode/clear_modes as
direct delegates over the existing core. Clear removes all flags without
restoring the constructor default. Preserve shared Context/AST/engine mode
identity, immediate flag visibility, unchanged old nodes, selected symbolic
owners, physical state, taint, counters, callback order, committed mutations
after errors and concrete-kind sticky suppression. Add no production
dependency, storage algorithm, callback-list mutation or engine reset.
[Plan](callback-mode-plan.md) |
[Primary-source contracts](research/callback-mode-contracts.md) |
[Deferred CPU-state constraints](research/concrete-state-contracts.md).

Evidence: The source-pinned native matrix freezes 2,500 scenarios with a
baseline and ten deterministic comparisons each. An independent finite
model checks all 26,700 complete rows and 227,000 object fields per pass.
Four valid JSON variants and 68 malformed requests yield 2,572 future bridge
inputs. Coverage includes all twelve modes, both ARM targets, direct and
five callback-kind entry, ordered callbacks, failure/retry, unconfigured
direct/symbolic dispatch, retained AstContext BVOR shortcut/constant-folding
identity and old-node preservation. Selected seed owner IDs, physical/taint
state and both symbolic counters are observed. Temporary engine snapshots
are released before control/callback boundaries. Enclosing MEMORY_ARRAY
write allocation is separately modeled; mode mutation itself allocates no
symbolic IDs. No behavior waiver or float tolerance is introduced.

All 43 retained adapters rebuild and freshly match 69,562 native/Rust cases.
The measured map retains every recording source pin. Workspace fmt, locked
offline all-target check, warnings-denied Clippy, 740 tests and release build
pass. Native source/DLL identities, all source-lock entries and the retained
source-aware gate executable are checked.
[Validation](callback-mode-planning/validation.json) |
[Measured map](callback-mode-planning/PORT_MAP.md).

Preservation: The initial 4,855-file dirty boundary remains intact through
4,852 unchanged files and three exact documentation before-images.
Production Rust, Cargo files, prior plans, generated bindings, recordings,
source locks and historical proofs remain unchanged. The new verifier
reuses retained replay mechanics only in memory with its own output root
and preservation boundary; historical verifiers/reports are not resealed.

Consequences: Stop for approval before generating a bridge or implementing
production changes. No new Rust diff/gate, benchmark, shadow, source
activation or library lift is claimed. Nested dispatch, symbolic null-return
failure, array/aligned read branches and full registry/path/owner lifetime
are not newly measured. Finite rows do not establish complete API/application
equivalence. Existing Rust borrow-conflict boundaries and prior native
allocation, ID-wraparound, invalid-metadata/private-state, invalidated-reference,
cyclic-graph and unbounded-recursion exclusions remain. Callback-list and
Context lifecycle mutation, CPU-state replacement, BasicBlock simplification,
segment arithmetic, ARM execution/IR, solver and LLVM remain separate.

## ADR-083: Implement Context and callback-scoped mode controls

Status: completed (2026-11-24), claim `codex-callback-mode-2026-11-24`.
The user approved the ADR-082 plan with "是".

Context: The approved unit completes Context mode facades over the existing
shared Modes object. Native mode controls require no architecture/engine,
clear every flag including PC_TRACKING_SYMBOLIC, and retain committed changes
if a later callback fails. Preserve the frozen native observer/model and all
earlier dirty work while implementing exactly these three delegates.

Decision: Add owning clear_modes and scoped set_mode/clear_modes. Keep the
same shared mode owner, existing AST contexts/nodes, symbolic/taint engines,
physical state, owner containers, counters and callback suppression. Do not
replace clear with a default Modes object or reset callback flags. Add no
production dependency, mode consumer, storage or lifecycle algorithm. The
new PyO3 package is a verification adapter over binding-free production cores.
[Checkpoint](callback-mode-unit/CHECKPOINT.md).

Evidence: All 2,783 recorded cases match exactly, including 2,572 frozen
planning inputs. Source-aware gate passes 12/12; four generated shadow modes
replay the entire corpus with no mismatches, including a checked original
override. The unchanged native matrix repeats 2,500 scenarios ten times,
checking all 26,700 complete model rows and 227,000 object fields per pass.
Five new binding-free integration tests and two bridge tests pass. Snapshots
query actual flags, retained-AST BVOR factory identity, old-node kind/value,
selected seed owner/physical/taint state and both ID counters. Temporary
registry copies die before controls/callbacks. Enclosing memory-write ARRAY/
STORE allocations are separate from allocation-free mode controls.

Twelve additive native/Rust JSON traps cover overwritten NaN/Infinity,
escaped duplicate keys, an oversized ignored integer and a deeply nested
ignored value, with 120 deterministic native comparisons. Keep the initial
recording and frozen plan unchanged. The verification adapter uses Python's
stdlib JSON parser through existing PyO3 to preserve these exact rules;
Rust does not import the original adapter/observer. Production dependency
trees remain binding-free. No known-difference waiver or float tolerance
change is introduced.

All 43 retained adapters rebuild and freshly match 69,562 native/Rust cases.
The map contains 44 adapters and 72,345 recorded cases with unchanged source
pins; the twelve additive JSON cases are separate. Workspace fmt, locked
offline all-target checks, warnings-denied Clippy, 747 tests, debug and
release builds pass. Fixture timing including bridge/serialization is
213.302 us native versus 71.440 us Rust, 2.99x, with a ship verdict. This
does not measure direct mode methods, ARM execution or application speed.
[Validation](callback-mode-integration/validation.json) |
[Audit](callback-mode-integration/AUDIT.md).

Preservation: The initial 4,933-file dirty boundary is preserved through
4,927 unchanged files and six exact approved before-images. Frozen planning,
prior recordings, generated wrappers, source locks and historical evidence
retain their bytes. Cargo adds only this verification package; all prior
dependency entries and production manifests are unchanged. All 39 source-lock
entries, 51 researched native sources, pinned checkout, observer/dependency
DLLs and retained source-aware gate executable are checked. Historical
verifiers/reports retain their original preservation boundaries.

Consequences: Stop at this completed unit; no original binding activation
or subsequent unit is started. Nested callback dispatch, symbolic null-return
failure, array/aligned read branches and full registry/path/owner lifetime
are not newly measured. Finite rows do not establish full API/application
equivalence. Existing Rust borrow conflicts and prior allocation, ID-wraparound,
invalid-metadata/private-state, invalidated-reference, cyclic-graph and
unbounded-recursion exclusions remain. Callback-list/Context lifecycle
mutation, CPU-state replacement, BasicBlock simplification, segment arithmetic,
ARM execution/IR, solver and LLVM remain separate.

## ADR-084: Plan callback-scoped registration and live append dispatch

Status: native planning complete (2026-11-24), claim
`codex-callback-registration-plan-2026-11-24`. Production implementation
awaits approval of this concrete unit.

Context: The user requested rust-anything continuation after ADR-083.
Scoped callbacks cannot register new callbacks. The pinned native stores
callbacks in std::list and visits newly appended entries during the same
range-for traversal; the Rust loops capture an initial Vec length. Removal
and clearing can invalidate active native iterators and need a separate
contract rather than treating every mutation as an ordinary delegate.

Decision: Propose six scoped registration delegates using existing typed
closures/CallbackId ownership, and live-length iteration in the symbolic,
generic concrete and separate memory-read loops. Clone only the current Rc
before invoking it. Preserve existing-tail and duplicate-ID order, immediate
cross-kind effects, same-kind concrete suppression, guarded symbolic reentry,
committed appends after throws/null returns and per-memory-callback LEA
refresh. No new dependency, storage replacement, traversal/recursion cap,
callback-removal/clear facade or Context lifecycle operation.
[Plan](callback-registration-plan.md) |
[Primary-source contracts](research/callback-list-contracts.md).

Evidence: The source-pinned observer freezes 2,862 scenarios with a baseline
and ten deterministic comparisons each. A source-derived finite model checks
all 51,870 complete event/snapshot rows and 224,202 row fields per pass.
The matrix crosses both ARM targets, all five callback kinds, unconfigured
symbolic dispatch/concrete registration, existing/empty targets, one/two
same-ID additions, finite chain depths zero through two, same/cross-kind
nesting, success/throw/null results and retries. Six actual mutable memory
operand scenarios check live LEA refresh and callback/refresh failure tails.
Eight valid JSON variants and 123 malformed requests produce 2,993 future
bridge inputs across both exports. Selected owner IDs, AST identity/value,
physical/taint/mode state and both counters are checked. Temporary engine
observation copies die before callback boundaries. No behavior waiver or
float tolerance change is introduced.

All 44 retained adapters rebuild and freshly match 72,345 native/Rust cases.
The measured map preserves all recording source pins. Workspace fmt, locked
offline all-target checks, warnings-denied Clippy, 747 tests and release
build pass. Source locks, 52 researched native sources, pinned checkout,
observer/dependency DLLs and retained source-aware gate executable are checked.
[Validation](callback-registration-planning/validation.json) |
[Measured map](callback-registration-planning/PORT_MAP.md).

Preservation: The initial 5,038-file boundary is preserved through 5,035
unchanged files and three exact documentation before-images. Production Rust,
Cargo files, earlier plans, recordings, generated bindings, source locks and
historical evidence retain their bytes. New retained replay mechanics are
reused only in memory with this checkpoint's preservation boundary/output
root. Historical verifiers/reports are neither edited nor resealed.

Consequences: Stop for approval before bridge generation or production
implementation. No new Rust diff/gate, benchmark, shadow, source activation
or library lift is claimed. Finite traces do not establish full API or
application equivalence. Symbolic replacement nodes, full registry/path/weak
owner lifetimes, disabled read callbacks, array/aligned branches, appends from a nested callback
targeting an ancestor active traversal and ARM execution are not newly
measured. Unbounded appends/recursion remain caller termination conditions.
Existing Rust borrow conflicts and native allocation, ID-wraparound,
invalid-metadata/private-state, invalidated-reference and cyclic-graph
exclusions remain. Scoped removal/clear, Context lifecycle, CPU-state
replacement, BasicBlock simplification, segment arithmetic, ARM execution/IR,
solver and LLVM stay separate. Approval permits this one concrete unit only.

## ADR-085: Implement callback-scoped registration and live append dispatch

Status: completed (2026-11-24), claim `codex-callback-registration-2026-11-24`.
The user approved the ADR-084 plan with "?".

Context: Native callback stores are std::list. Appends during traversal are
immediately visible after the existing tail; capturing an initial Rust Vec
length would omit those calls. The scoped callback view lacked registration
methods. Implement this bounded approved unit while preserving the frozen
observer/model, recorded behavior and earlier dirty workspace contents.

Decision: Add all six scoped typed registration delegates over the existing
owning APIs, and use live-length iteration in the three existing loops.
Retain only the current Rc before invocation so Vec reallocation is safe.
Preserve duplicate identities/insertion order, immediate cross-kind nested
visibility, concrete suppression, guarded symbolic reentry, committed
throw/null appends and symbolic retries. Retain the separate memory-read
callback/LEA-refresh/suppression sequence. Add no traversal/recursion cap,
new callback store, removal/clear facade, lifecycle or production dependency.
[Checkpoint](callback-registration-unit/CHECKPOINT.md).

Evidence: All 3,415 recorded cases match exactly, including all 2,993 frozen
planning inputs across two exports. Source-aware gate passes 12/12; four
generated shadow modes replay both exports with no mismatches, including
an explicitly checked original override. The unchanged native matrix repeats
2,862 scenarios ten times, checking all 51,870 complete source-derived
rows and 224,202 row fields per pass. Seven new binding-free tests and
three bridge tests pass. Coverage includes bounded live append chains,
existing tails, equal IDs, unconfigured registration, all five kinds,
same/cross-kind nesting, throws/nulls, committed state and retries. Six
scenarios edit actual memory operands and check LEA refresh/failure order.

Snapshots query actual retained AST identity/value, selected seed owner IDs,
physical/taint/mode state and both symbolic counters. Registry observation
copies die before callback boundaries. During a nested failing LEA register
callback, the Rust fixture consumes an actual pre-refresh operand clone;
it cannot borrow the already-active mutable operand again. This observation
mechanism creates no new full lifetime-equivalence claim.

Twenty-four separate native/Rust JSON traps cover overwritten NaN/Infinity,
escaped/duplicate keys, negative zero, exact integer flags, large ignored
integers, excessive integer digits and deep ignored nesting, with 240 native
deterministic comparisons. Initial recordings/frozen planning retain their
bytes. Verification uses Python stdlib JSON through existing PyO3; Rust
never imports the original adapter/observer. Production remains binding-free.
No known-difference waiver or float tolerance change is introduced.

All 44 retained adapters rebuild and freshly match 72,345 native/Rust cases.
The map has 45 adapters and 75,760 recorded cases with unchanged source pins.
Workspace fmt, locked offline all-target checks, warnings-denied Clippy,
757 tests, debug and release builds pass. Bridge-inclusive recorded-fixture
averages: scenario 181.839 us native versus 33.378 us Rust, 5.45x;
lea_scenario 7.982 us versus 3.508 us, 2.28x. Both receive a ship verdict,
geometric mean 3.52x. These include malformed requests and do not measure
direct registration methods, ARM execution or application speed.
[Validation](callback-registration-integration/validation.json) |
[Audit](callback-registration-integration/AUDIT.md).

Preservation: The initial 5,115-file boundary is preserved through 5,109
unchanged files and six exact approved before-images. Cargo adds only this
verification package; every existing dependency entry/production manifest
is unchanged. Frozen planning, original recordings, generated wrappers and
shadows, source locks and historical proofs retain their bytes. All 39
source-lock entries, 52 researched native sources, pinned checkout,
observer/dependency DLLs and retained source-aware gate tool are checked.
Historical verifiers and reports retain their original boundaries.

Consequences: Stop at this completed unit. No original binding is activated
and no next unit started. Finite traces do not establish full public API or
application equivalence. Symbolic replacement nodes, appends from nested
callbacks to an ancestor active kind, full registry/path/weak-owner lifetime,
disabled read callbacks and array/aligned branches are not newly measured.
Existing Rust borrow conflicts and native allocation, ID-wraparound,
invalid-metadata/private-state, invalidated-reference, cyclic-graph and
unbounded-recursion exclusions remain. Scoped removal/clear and Context
lifecycle, CPU-state replacement, BasicBlock simplification, segment
arithmetic, ARM execution/IR, solver and LLVM remain separate.

## ADR-086: Plan callback-scoped removal and stable live traversal

Status: native planning completed (2026-11-24), implementation awaits
approval; claim `codex-callback-removal-plan-2026-11-24`.

Context: The user requested continuing rust-anything after completed
ADR-085 registration. Native std::list permits erasing earlier/later
nonactive entries during dispatch. The existing Rust Vec cursor increments
its previous index and would skip a surviving callback after an earlier
erasure. The scoped callback view currently has no removal method.

Decision: Prepare [one concrete unit](callback-removal-plan.md): add scoped
remove_callback and relocate each existing traversal using its current Rc
registration identity, after LEA refresh for memory reads. Keep the current
Vec/Rc stores, first-ID removal and constant-time unchanged-slot path.
Preserve duplicate IDs, nested ancestor edits, remove/append visibility,
prompt noncurrent capture release, exact missing-ID errors, committed
throws/nulls and concrete suppression. No new production dependency or
active-traversal registry is required.

Only nonactive native entry erasure is in the proposed equivalence domain.
Normal return after active erasure invalidates the native iterator;
exception-after-erasure callable/capture lifetime combinations remain
uncharacterized rather than categorically undefined. Proposed safe Rust
extension, explicitly subject to this plan's approval: when the current Rc
anchor is gone, end that affected traversal after callback/LEA success,
retaining normal results and suppression reset without inventing an error.
No native parity is claimed for active erasures. Scoped clear stays separate;
existing owning clear is measured between traversals and after unwinding.
[Primary-source contracts](research/callback-removal-contracts.md).

Evidence: 4,104 modeled native scenarios, each with a baseline and ten
deterministic comparisons (41,040 comparisons); every 86,873 complete row
and 431,611 row field is independently source-derived per pass. Twelve
JSON variants and 147 malformed requests yield 4,263 future bridge inputs
across two exports. Includes all five kinds, both ARM targets and
unconfigured symbolic dispatch; earlier/later/duplicate/same-active-ID
removals, caught/uncaught absence, append after erase, nested nonactive
ancestor erasure, throw/null retries, owning clear/re-registration and
48 actual mutable memory/LEA scenarios. Closure-capture weak probes measure
prompt release and surviving captures; they do not establish full AST or
registry lifetimes, destructor order/reentry or arbitrary node replacement.

All 45 retained adapters rebuild and freshly match 75,760 native/Rust cases.
The measured map retains every recording source pin. Workspace fmt, locked
offline all-target check, warnings-denied Clippy, 757 tests and release build
pass. [Validation](callback-removal-planning/validation.json) |
[Measured map](callback-removal-planning/PORT_MAP.md).

Preservation: The initial 5,224-file dirty boundary is preserved through
5,221 unchanged files and three exact documentation before-images.
Production Rust, Cargo, previous plans, recordings, generated wrappers and
shadows, source locks and historical evidence retain their bytes. The
new verifier reuses old helpers only in memory, with its own preservation
boundary, and checks pinned sources, dependency/observer DLLs and the
retained source-aware gate executable. Old reports are not resealed.

Consequences: Stop for approval of this concrete plan before generating a
bridge or implementing production changes. This checkpoint claims no new
Rust diff/gate/benchmark/shadow or source activation. Finite witnesses do
not establish complete public API/application equivalence. Active erasure,
scoped clear, destructor reentry, symbolic replacement nodes, full registry/
path/AST weak-owner lifetime, disabled reads and array/aligned branches are
not newly measured. Context lifecycle, CPU-state replacement, BasicBlock
simplification, segment arithmetic, ARM execution/IR, solver and LLVM remain
separate. Approval permits implementation of this one concrete unit only.

## ADR-087: Implement callback-scoped removal and stable live traversal

Status: completed (2026-11-24), claim `codex-callback-removal-2026-11-24`.
The user approved the concrete ADR-086 plan with "是".

Context: Native std::list permits erasure of a nonactive earlier/later
entry during callback dispatch. Incrementing the old Vec index after an
earlier erasure skips the next surviving entry. Scoped callbacks lacked
a removal delegate. Implement this approved bounded unit while preserving
all frozen planning and earlier dirty workspace contents.

Decision: Add CallbackContext::remove_callback and use current Rc identity
to advance the three dispatch loops. Retain the unchanged-slot fast path,
Vec/Rc stores, first-ID removal and short list borrows. Equal public IDs
are distinct registrations. Keep live append, nested ancestor edits,
prompt noncurrent capture release, committed throw/null removals, exact
missing-ID errors, concrete suppression and symbolic retry behavior.
Locate the next memory callback only after LEA refresh succeeds.
[Checkpoint](callback-removal-unit/CHECKPOINT.md).

Implement the explicitly approved safe Rust extension: if an active anchor
was erased, finish that affected traversal after callback/LEA success,
retaining the symbolic result and ordinary suppression reset. Errors still
propagate at their original stage. This has no native-equivalence claim:
ordinary-return native active erasure invalidates its iterator, while
exception-after-erasure lifetimes remain separately uncharacterized.
No new error, panic, dispatch registry, traversal cap, production dependency,
callback-storage representation or scoped clear API is added.

Evidence: All 4,685 recorded cases match, including all 4,263 frozen inputs
across two exports; source-aware gate passes 12/12 and four shadow modes
have no mismatches. Eight new binding-free tests and three bridge tests
pass. Three binding-free tests specifically exercise the safe Rust extension
separately from native-equivalence witnesses. The unchanged native matrix
repeats 4,104 scenarios ten times, checking every 86,873 complete source-
derived row and 431,611 field per pass. Includes prior/next/duplicate/
same-active-ID erasure, caught/uncaught absence, append, nested ancestor
edits, committed throws/nulls, retries, post-unwind owning clear and
48 actual operand/LEA cases. Weak capture probes and complete state rows
retain their finite lifetime/observation boundaries.

Twenty-four separate JSON traps also match with 240 native deterministic
comparisons. Python stdlib JSON remains verification transport through
existing PyO3 only; Rust never imports the original adapter or observer.
Production stays binding-free. No known-difference waiver, float tolerance
change or initial recording edit is introduced.

All 45 retained adapters rebuild and freshly match 75,760 native/Rust cases.
The map has 46 adapters and 80,445 cases with unchanged recording pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
768 tests, debug and release builds pass. Bridge-inclusive fixture averages:
scenario 197.730 us native versus 44.414 us Rust (4.45x); lea_scenario
35.492 us versus 8.462 us (4.19x), geometric mean 4.32x, both ship verdicts.
These include malformed requests and measure scenario/transport costs,
not direct removal-method, ARM instruction or application speed.
[Validation](callback-removal-integration/validation.json) |
[Audit](callback-removal-integration/AUDIT.md).

Preservation: The initial 5,302-file dirty boundary is preserved through
5,296 unchanged files and six exact approved before-images. Cargo adds only
this verification package; previous dependency entries and production
manifests retain their bytes. Frozen plans, recordings, generated wrappers/
shadows and historical proofs are unchanged. All 39 source-lock entries,
52 native source fingerprints, pinned checkout, observer/dependency DLLs
and retained source-aware gate executable are checked. Historical verifiers
keep their original preservation boundaries and are not resealed.

Consequences: Stop after this completed approved unit. No original binding
is activated or next unit started. Finite traces do not establish complete
API/application equivalence. Arbitrary symbolic replacement, destructor
order/reentry, full registry/path/AST weak-owner lifetimes, disabled reads,
array/aligned branches and native active-erasure behavior are not newly
measured. Existing borrow conflicts and allocation/ID-wraparound/invalid-
metadata/private-state/invalidated-reference/cyclic-graph/unbounded-recursion
boundaries remain. Scoped clear and Context lifecycle, CPU-state replacement,
BasicBlock simplification, segment arithmetic, ARM execution/IR, solver
and LLVM remain separate.

## ADR-088: Plan native idle clearing and an explicit scoped Rust extension

Status: planning completed (2026-11-24); implementation awaits approval.
Claim `codex-callback-clear-plan-2026-11-24`.

Context: The user requested continuing rust-anything after completed
ADR-087 scoped removal. Owning clear already exists. A scoped clear delegate
would erase every active native range-for anchor; ordinary-return paths
cannot supply native parity evidence. Exception/null-after-clear lifetime
variants remain uncharacterized, rather than all being declared undefined.

Decision: Prepare [one concrete unit](callback-clear-plan.md) adding a
scoped clear_callbacks delegate and owning/scoped documentation. Preserve
the existing stores, suppression, three loops and Rc cursor helper. Propose
an explicit Rust-only policy: clear immediately, retain only the current
and suspended Rcs, finish callbacks/LEA refresh with original error order,
and end each erased traversal after success. Re-registration survives for
fresh dispatch but same-ID callbacks cannot revive erased Rc anchors.
Clear never resets concrete suppression. No new production dependency,
unsafe code, traversal cap, active-stack registry or source activation.
[Primary-source contracts](research/callback-clear-contracts.md).

Evidence: Native clear is exercised only after all traversal returns/unwinds.
The new source-derived model checks all 60,224 complete rows and 577,472
fields/pass across 3,200 scenarios, repeated ten times (32,000 comparisons).
The matrix covers both ARM targets, unconfigured symbolic dispatch, all
five kinds, duplicate IDs, repeated clear, success/throw/null, all 32
reinstallation masks, defined-guard behavior and finite capture weak probes.
Six valid JSON variants and 83 malformed requests produce 3,289 frozen
future bridge inputs. Active clear, LEA refresh policy, post-clear missing
removal and full graph/registry/path lifetimes are not newly native-modeled.
Separate binding-free Rust-only policy tests are specified in the plan.

All 46 retained adapters rebuild and freshly match 80,445 native/Rust cases;
the measured map preserves all recording source pins. Workspace fmt, locked
offline all-target check, warnings-denied Clippy, 768 tests and release build
pass. The initial 5,408-file dirty boundary is preserved through 5,405
unchanged files and three exact documentation before-images. Production,
Cargo, prior plans/recordings/generated files and historical evidence retain
their bytes. Source locks, 52 native sources, pinned checkout, native and
observer/dependency DLLs and source-aware gate tool are checked. Historical
verifiers are not resealed. [Validation](callback-clear-planning/validation.json).

Consequences: Wait for approval of this one concrete unit and its explicit
scoped Rust extension before bridge generation or production changes.
Idle native replay cannot establish active scoped-clear equivalence. No
new scoped method/bridge, Rust diff/gate/bench/shadow or activation is
claimed. Destructor order/reentry, arbitrary destructor effects, full
owner lifetimes, disabled/array/aligned reads, Context lifecycle, CPU-state
replacement, BasicBlock simplification, segment arithmetic, ARM execution/IR,
solver and LLVM remain separate. Existing borrow-conflict, invalid-metadata,
allocation/ID-overflow, cycle and unbounded-recursion exclusions remain.

## ADR-089: Implement the scoped callback-clear delegate and approved Rust policy

Status: completed (2026-11-24), claim `codex-callback-clear-2026-11-24`.
The user approved ADR-088 with "yes", including the scoped Rust-only policy.

Context: Owning clear already empties the five callback stores without
resetting suppression. Scoped callbacks lacked that delegate. Native active
clear invalidates traversal anchors, so idle native parity and active Rust
policy require separate evidence domains. Preserve frozen ADR-088 planning
and the initial dirty workspace while implementing this one approved unit.

Decision: Add CallbackContext::clear_callbacks and owning/scoped docstrings.
Reuse the existing owning method, three loops, current-Rc cursor helper,
Vec/Rc storage and error/suppression paths. Clear immediately, retain only
each current/suspended Rc, finish callback/LEA work with its original error
precedence, and end erased traversals after success. Same-ID re-registration
remains available to fresh dispatch but cannot revive an erased Rc anchor.
No unsafe code, cap, dispatch registry, new production dependency or storage
change. [Checkpoint](callback-clear-unit/CHECKPOINT.md).

Native evidence: 3,500 exact recorded cases, including all 3,289 frozen
inputs; source-aware gate 12/12 and four zero-mismatch shadow modes. The
unchanged matrix repeats 3,200 native idle scenarios ten times and checks
all 60,224 complete modeled rows and 577,472 fields/pass. Native clear runs
only after every invocation returns/unwinds. Twenty-four separate JSON
traps also match original/Rust, with 240 repeated original-adapter comparisons.
State snapshots query actual AST identity/value, selected seed owners,
physical/taint/mode state, counters, defined guard and finite capture weak
probes. Temporary observation owners die before later callback boundaries.
Python stdlib JSON is verification-only through existing PyO3; the Rust port
never imports the original adapter/observer. No known-difference waiver,
recording edit or float tolerance change.

Scoped policy evidence: nine binding-free Rust-only tests cover all five
kinds and immutable/mutable memory facades, immediate/idempotent clear,
same-ID re-registration, nested visibility and concrete suppression,
cross-kind and guarded symbolic ancestors, current/suspended/noncurrent
capture retention, committed errors/nulls and actual LEA success/failure.
Refresh can invoke newly registered register callbacks; callback failure
still skips refresh. Sticky memory/register retries remain. Three new
verification-port tests check JSON rules and native idle scenarios. These
Rust-only tests supply zero native active-clear cases or performance claims.
Clear-then-throw/null native lifetime variants remain uncharacterized.

All 46 retained adapters rebuild and freshly match 80,445 native/Rust cases.
The map has 47 adapters and 83,945 cases with unchanged source pins. Workspace
fmt, locked offline all-target check, warnings-denied Clippy, 780 tests and
debug/release builds pass. Idle scenario/transport timing is 248.025 us native
versus 64.527 us Rust (3.84x), with a ship verdict; this includes malformed
requests, JSON, setup and observations. It measures neither the direct
clear method, active clear, ARM execution nor application speed.
[Validation](callback-clear-integration/validation.json).

Preservation: The initial 5,487-file dirty boundary is preserved through
5,481 unchanged files and six exact approved before-images. Cargo adds only
the new verification package. Existing dependency entries, production
manifests, frozen planning, recordings, generated files and historical
proofs retain their bytes. All 39 source locks, 52 researched native sources,
pinned checkout, native/observer/dependency DLLs and source-aware gate tool
are checked. Historical verifiers retain their own boundaries and are not
resealed. [Audit](callback-clear-integration/AUDIT.md).

Consequences: Stop at this completed approved unit. No source activation
or next-unit work. Native active-clear equivalence, destructor order/reentry,
full graph/registry/path ownership, arbitrary symbolic replacements,
disabled/array/aligned reads, Context lifecycle, CPU-state replacement,
BasicBlock simplification, segment arithmetic, ARM execution/IR, solver
and LLVM remain separate. Existing invalid-metadata, allocation/ID-overflow,
borrow-conflict, cyclic-graph and unbounded-recursion boundaries remain.

## ADR-090: Plan callback-scoped physical architecture clearing

Status: planning completed (2026-11-24); implementation awaits approval.
Claim `codex-callback-architecture-clear-plan-2026-11-24`.

Context: The user requested continuing rust-anything after completed ADR-089.
Owning architecture clear already exists; the scoped callback view lacks its
delegate. The pinned native method clears physical CPU storage without
replacing the CPU/engines or erasing callback anchors. Its active-callback
contract can therefore be characterized separately from reset/reselection
and donor CPU-state replacement.

Decision: Prepare [one concrete plan](callback-architecture-clear-plan.md)
adding CallbackContext::clear_architecture and owning/scoped documentation.
Reuse existing clear algorithms, owners, stores, cursors and suppression.
Preserve symbolic seed owners/values, modes, counters, taint, AST, callbacks,
Thumb and exclusive tags. Pending reads see cleared values; successful writes
follow the clear and use existing concretization. Callback/refresh failures
retain committed clear and sticky concrete suppression. Memory LEA refresh
uses the header's force=true default, updating both AST and numeric address.
No new production dependency, unsafe code, callback policy or activation.
[Primary-source contracts](research/callback-architecture-clear-contracts.md).

Evidence: The new native observer and independent source-derived model check
every 11,346 complete row and 92,184 field/pass across 480 scenarios, repeated
ten times (4,800 deterministic comparisons). The matrix includes both ARM
targets, all five kinds, duplicate IDs, both callback positions, repeated
clear, same/cross-kind nesting, pending reads/writes, callback throw/null,
retry suppression, actual LEA refresh/errors, retained state/capture probes,
Thumb/exclusive tags and propagated unconfigured symbolic errors. Six JSON
variants and 112 malformed inputs yield 598 frozen future bridge inputs.
IT survival is source-derived without a new decoder witness; caught
unconfigured errors, area clears, symbolic LEA bases, clear from a refresh
callback, full owner lifetimes and ARRAY/ALIGNED branches are not newly
measured. Native fixture injections and boundaries are explicit in the plan.
The future unit reference will project only the native-only exclusive-tag
snapshot field out before recording, checked against the same projection of
these frozen observations. All unprojected native evidence remains unchanged.
The Context bridge must not synthesize tag constants or claim an unavailable
Context query; tag survival receives separate real CPU-core tests.

All 47 retained adapters rebuild and freshly match 83,945 native/Rust cases.
The isolated measured map preserves all recording source pins. Workspace
fmt, locked offline all-target checks, warnings-denied Clippy, 780 tests and
release build pass. The initial 5,591-file workspace boundary is preserved
through 5,588 unchanged files and three exact documentation before-images.
Production Rust, Cargo, prior plans/recordings/generated files and historical
proofs retain their bytes. Source locks, researched native sources, pinned
checkout, retained observer/dependency DLLs and source-aware gate tool are
checked. Historical verifiers retain their original boundaries.
[Validation](callback-architecture-clear-planning/validation.json).

Consequences: Wait for approval of this concrete plan and one scoped delegate
before bridge generation or production changes. No new Rust diff/gate/bench,
shadow or source activation is claimed. Native active physical clear must
not be conflated with ADR-089's Rust-only registration-clear policy.
Context reset/reselection, concrete CPU-state replacement, BasicBlock
simplification, segment arithmetic, ARM execution/IR, solver and LLVM remain
separate. Existing invalid-metadata, allocation/ID-overflow, borrow-conflict,
cyclic-graph, unbounded-recursion and destructor-reentry boundaries remain.

## ADR-091: Implement callback-scoped physical architecture clearing

Status: completed (2026-11-24), claim
`codex-callback-architecture-clear-2026-11-24`. The user approved ADR-090 with
"是", including its explicit native-only exclusive-field output projection.

Context: Owning architecture clear already preserves CPU/engine ownership
and callback anchors while zeroing physical values. Scoped callbacks lacked
its delegate. The approved plan characterized active physical clearing
separately from registration clearing, Context reset/reselection and donor
CPU replacement. Frozen planning and the initial dirty workspace must remain
reproducible while implementing this one unit.

Decision: Add CallbackContext::clear_architecture and concise owning/scoped
docstrings. Delegate to the existing owner and retain CPU clear algorithms,
engine/mode/AST owners, symbolic seeds/values, taint, IDs, callback storage,
cursors and suppression. Pending reads/writes and callback/LEA failures
follow existing order. No unsafe code, traversal cap, production dependency
or new active-anchor policy. [Checkpoint](callback-architecture-clear-unit/CHECKPOINT.md).

Evidence: All 809 recorded original/Rust cases match, including all 598
frozen inputs. Recording preceded implementation; only native-only exclusive
snapshots were projected out in the new reference before recording. Every
remaining frozen row/key stays in the unit diff. Unprojected native/model
evidence retains its bytes. Source-aware gate passes 12/12 and four shadow
modes have zero mismatches. Eight binding-free tests and three verification
tests pass. The unchanged native matrix repeats 480 scenarios ten times,
checking all 11,346 complete unprojected rows and 92,184 fields/pass.
Twenty-four separate JSON traps match with 240 repeated original comparisons.
Parsing uses Python stdlib JSON through existing verification PyO3 only;
production imports no model, Python adapter or native observer.

The scoped trace has no Thumb query: it carries the last actual owning
observation, and actual owning observations/direct tests check post-dispatch
Thumb. Real standalone CPU-core tests separately seed/query exclusive tags,
including wrapped addresses. They do not claim private tagged Context access.
IT decoder survival remains source-derived without a new decoder witness.
Direct tests also cover all five kinds plus both memory facades, both slots,
repeated clear, committed errors/sticky retry, symbolic null, caught/propagated
unconfigured errors, nested concrete visibility/suppression, retained seeds/
AST/taint/captures and actual LEA refresh success/failure. Finite capture
checks do not establish full graph/registry/path or destructor lifetimes.

All 47 retained adapters rebuild and freshly match 83,945 native/Rust cases.
The map has 48 adapters/84,754 cases with unchanged recording source pins.
Workspace fmt, locked offline all-target checks, warnings-denied Clippy,
791 tests and debug/release builds pass. Scenario timing averages
170.595 us native versus 44.234 us Rust, 3.86x, with a ship verdict. It
includes fixture setup, JSON/projection/serialization, malformed requests,
observations and bridge costs; it establishes no direct clear-method, ARM
execution or application speed. [Validation](callback-architecture-clear-integration/validation.json).

Preservation: The initial 5,671-file workspace boundary is retained through
5,665 unchanged files and six exact approved before-images. Cargo adds only
this verification package; all existing dependency entries and production
manifests retain their bytes. Frozen plans, recordings, generated wrappers/
shadows and historical evidence are unchanged. Source locks, researched
native sources, pinned checkout, selected retained observer/dependency DLLs
and source-aware gate tool are checked. Older verifiers are not resealed.
[Audit](callback-architecture-clear-integration/AUDIT.md).

Consequences: Stop after this completed approved unit. No original binding
activation or next unit. The whole-library migration remains incomplete.
Arbitrary symbolic replacements, full owner/destructor lifetimes, area/
disabled/ARRAY/ALIGNED branches, symbolic LEA bases and clear from a LEA
register callback are not newly measured. Context reset/reselection, donor
CPU-state replacement, BasicBlock simplification, segment arithmetic, ARM
execution/IR, solver and LLVM remain separate. Existing borrow conflicts,
invalid metadata, allocation/ID overflow, cyclic graphs and unbounded
recursion retain their boundaries.

## ADR-092: Plan callback-scoped Thumb queries and updates

Status: native planning completed (2026-11-24); implementation awaits approval.
Claim `codex-callback-thumb-plan-2026-11-24`.

Context: The user requested continuing rust-anything after completed ADR-091.
Owning lifecycle APIs already exist; exposing reset/reselection to suspended
native CPU/engine/callback methods would require a separate owner/anchor
policy. The smaller scoped Thumb gap has a defined native contract and also
explains why ADR-091's callback-local Thumb trace cached an owning observation.

Decision: Prepare [one concrete plan](callback-thumb-plan.md) adding only
CallbackContext::is_thumb and set_thumb, delegating to the existing owner
with concise owning/scoped docs. Actual scoped queries report ARM32's current
flag; AArch64/unconfigured return false and ignore setters. Preserve CPU/
engine owners, PC assignment, callback storage/traversal/suppression, modes,
AST/symbolic/taint state and LEA order. No production dependency, unsafe code,
new callback policy or source activation. Preserve ADR-091's cached trace and
all historical evidence as recorded; do not strengthen its claim retroactively.
[Primary-source contracts](research/callback-thumb-contracts.md).

Evidence: The new pinned native observer and independent source-derived model
match 1,056 scenarios, repeated ten times (10,560 deterministic comparisons).
Every complete ordered row is checked: 25,400 rows and 212,984 fields/pass.
The matrix covers ARM32/AArch64 and unconfigured explicit symbolic dispatch,
all five kinds, initial true/false, either setter value, duplicate-ID slots,
repeated setters, same/cross-kind nesting, callback throw/symbolic null,
actual odd/even PC writes, committed failures/sticky retry, actual LEA
success/failure, representative seeds/modes/taint/counters/AST/captures.
Every Thumb field is an actual native query; there is no output projection.
Six valid transport variants and 139 malformed inputs freeze 1,201 future
bridge inputs. In particular, a callback can observe false before a pending
successful odd ARM32 PC write turns Thumb back on; an exception skips that
write but preserves the setter and concrete-kind suppression.

Analyzer start_here is callback_thumb.py: one adapter package, wave 0,
ready/readiness 84, PyO3, no keep/blocked units or external dependencies.
The adapter's fixed-tuple indexing, schema membership and exact integer
validation risks were inspected. This seam does not analyze the entire C++
library. Verification may use stdlib JSON through existing PyO3 only;
production remains binding-free and may not import the native/model adapter.

All 48 retained adapters rebuild and freshly match 84,754 native/Rust cases.
The isolated map preserves every recording source pin. Workspace fmt, locked
offline all-target check, warnings-denied Clippy, 791 tests and debug/release
builds pass. The initial 5,781-file dirty boundary is preserved through
5,778 unchanged files and three exact documentation before-images.
Production Rust, Cargo, recordings/generated files and historical proofs
retain their bytes. Source locks, researched native sources, pinned checkout,
selected observer/dependency DLLs and the source-aware gate tool are checked.
Historical verifiers retain their own boundaries and are not resealed.
[Validation](callback-thumb-planning/validation.json).

Consequences: Wait for approval of the concrete plan and its two delegates
before bridge generation, recording or production edits. No new Rust gate,
diff, benchmark, shadow or activation is claimed. This is one prospective
unit; the whole-library migration remains incomplete. Owning lifecycle is
kept; active scoped reset/reselection and donor CPU callback routing require
separate designs. Decoder/IT expansion, exclusive Context probes, full
owner/destructor lifetimes, disabled/array/aligned branches, BasicBlock
simplification, segment arithmetic, ARM execution/IR, solver and LLVM are
not newly measured. Existing invalid metadata, borrow conflict, allocation/
ID-overflow, cyclic graph and unbounded-recursion boundaries remain.

## ADR-093: Implement callback-scoped Thumb queries and updates

Status: completed (2026-11-24), claim `codex-callback-thumb-2026-11-24`.
The user approved ADR-092 with an explicit instruction to start.

Context: Owning Thumb access already existed, but callbacks lacked scoped
query/setter delegates. ADR-092 froze a native/model matrix for this bounded
contract, including PC/LEA ordering. The approved implementation must use
actual callback-local observations while preserving all historical evidence
and the dirty workspace. No active lifecycle exposure is part of this unit.

Decision: Add CallbackContext::is_thumb and set_thumb delegates plus concise
owning/scoped docs. ARM32 reads/writes its actual flag; AArch64/unconfigured
are false/no-op. Retain CPU and engine owners, PC assignment, callback
storage/traversal/suppression, LEA order and production dependencies. The
setter writes no PC and dispatches no callback. A later successful odd PC
write can make Thumb true after its callback observed false. Callback errors
retain the mutation, skip the pending write and preserve sticky suppression.
[Checkpoint](callback-thumb-unit/CHECKPOINT.md).

Evidence: All 1,412 recorded native/Rust cases match, including all 1,201
frozen planning inputs. Recording preceded production edits; the new reference
differs only in relative DLL path from the frozen adapter. Every new Thumb
trace field is an actual owning/scoped query, with no cache, output projection,
normalization, tolerance or known-difference waiver. ADR-091's cached trace
and all historical observations retain their boundaries and bytes.

Source-aware gate passes 12/12; four shadow modes replay all cases without
mismatches. Eight binding-free Rust tests cover all five kinds plus both
memory facades, true/false setters, repeated sets, duplicate-ID positions,
actual PC odd/even and two-callback ordering, committed errors/sticky retry,
unconfigured/configured null, nested visibility, representative retained
seed/AST/taint/mode/capture state and real LEA refresh success/failure.
Three bridge tests cover strict JSON and ordering. Twenty-four additional
JSON traps match, with 240 repeated original comparisons. Stdlib JSON uses
existing verification-only PyO3; production imports no adapter/model/native
observer and remains binding-free. No new unsafe code or callback policy.

The unchanged native matrix repeats 1,056 scenarios ten times (10,560
comparisons), checking all 25,400 complete ordered rows and 212,984 fields
per pass against an independent source-derived model. All 48 retained
adapters rebuild and freshly match 84,754 native/Rust cases. The measured
map has 49 adapters/86,166 cases with unchanged recording source pins.
Workspace fmt, locked offline all-target checks, warnings-denied Clippy,
802 tests and debug/release builds pass. Scenario timing is 199.787 us native versus 56.832 us Rust (3.52x),
with a ship verdict. This includes fixture setup, malformed requests,
JSON parsing/serialization, observations and bridge cost; it establishes
no direct Thumb-method, decoder, ARM execution or application speed.
[Validation](callback-thumb-integration/validation.json).

Preservation: All 5,862 initial files retain their boundary through 5,856
unchanged files and six exact before-images. Cargo adds only this verification
package; existing lock entries and production manifests are unchanged.
Frozen planning, previous recordings/generated files, source locks, researched
native sources, pinned checkout, selected observer/dependency DLLs and the
source-aware gate tool are checked. Historical verifiers are not resealed.
[Audit](callback-thumb-integration/AUDIT.md).

Consequences: Stop after this completed approved unit. No original source
activation or next-unit work. The whole-library migration remains incomplete.
Active scoped reset/reselection, donor CPU routing, decoder/IT expansion,
exclusive Context probes, arbitrary symbolic replacements, full graph/
registry/path/destructor lifetimes, disabled/ARRAY/ALIGNED branches,
BasicBlock simplification, segment arithmetic, ARM execution/IR, solver
and LLVM are not newly measured. Existing invalid metadata, borrow conflict,
allocation/ID-overflow, cyclic graph and unbounded-recursion boundaries remain.

## ADR-094: Plan valid-segment arithmetic in the shared ARM LEA builder

Status: native planning completed (2026-11-24), claim
`codex-lea-segment-plan-2026-11-24`; implementation awaits plan approval.

Context: The user requested continuing with rust-anything after completed
ADR-093. The shared LEA builder already constructs base/index/displacement
but omits the native optional segment stage. Donor CPU copying would also
copy donor callback routing, and BasicBlock simplification depends on that
copy plus ARM execution. Those contracts are not independent leaf changes.

Decision: Prepare the [concrete single-unit plan](lea-segment-plan.md) using
the pinned native observer and [primary-source research](research/lea-segment-contracts.md).
Propose segment addition through the existing register reader and SX factory,
with explicit current-CPU segment validity supplied by existing callers.
Preserve INVALID/foreign skips, staged callback reads, unsigned width wrap,
structure/hash, symbolic retained roots, force/publication and sticky retry.
No production dependency, unsafe code, lifecycle policy or source activation.

Evidence: 2,232 native scenarios repeat ten times, yielding 22,320 repeated
comparisons. The source-derived numeric model checks 183,328 fields over
23,340 ordered rows/pass: complete events and sixteen of nineteen fields in
each state row. SMT text/hash/depth remain frozen native regression fields,
without an independent model of those three algorithms. Six valid transport
variants and 124 malformed requests produce 2,362 future bridge inputs.
Every full output is retained without projection, tolerance or waiver.
The fixture explicitly anchors its symbolic variable node across callback
concretization; it does not prove arbitrary unanchored owner lifetimes.

All 49 retained adapters freshly match 86,166 native/Rust cases. The isolated
map preserves all recording source pins. Workspace fmt, locked offline
all-target check, warnings-denied Clippy, 802 tests and release build pass.
The initial 5,967 files are preserved through 5,964 unchanged files and three
exact documentation before-images. Production Rust, Cargo, old recordings,
generated bindings and historical evidence retain their bytes. Historical
verifiers are not resealed. [Validation](lea-segment-planning/validation.json).

Consequences: Wait for approval of this concrete one-unit plan before bridge
generation, recording or production edits. No new Rust diff/gate/benchmark,
shadow or activation is claimed. Broader base/index metadata validity,
arbitrary decorations/modes, active lifecycle replacement, donor routing,
BasicBlock simplification, ARM execution/IR, solver and LLVM remain separate.
Existing allocation, invalid-metadata, borrow-conflict, cyclic-graph and
unbounded-recursion boundaries remain; whole-library migration is incomplete.

## ADR-095: Implement valid-segment arithmetic in the shared ARM LEA builder

Status: completed (2026-11-24), claim `codex-lea-segment-2026-11-24`.
The user explicitly approved the concrete ADR-094 plan.

Context: The shared builder omitted the native optional segment stage.
ADR-094 froze its unsigned SX wrap, decorated/current symbolic reads,
force/publication, failure/retry and retained-root behavior without changing
historical evidence. This approval covers that one unit only.

Decision: Add the CPU-valid segment stage through the existing decorated
reader and SX factory. Supply explicit `segment_valid` from both existing
callers using metadata lookup without concrete reads. Skip INVALID/foreign
segments; preserve the existing base/index validity boundary. Use wrapping
unsigned width subtraction, retaining actual AST structure/hash/depth and
numeric behavior. Keep callback traversal/storage/suppression, no-segment
algorithms, lifecycle, production manifests and dependencies intact.
[Checkpoint](lea-segment-unit/CHECKPOINT.md).

Evidence: All 2,573 recorded cases match, including all 2,362 frozen inputs.
Recording preceded production edits; no recording, projection, normalization,
tolerance or waiver was changed. Source-aware gate passes 12/12; four shadow
modes have zero mismatches. Ten binding-free tests cover direct registry,
owning/scoped Context, both targets, unsigned wrap/signed widening, force,
validity skips, decoration-width error, all subbyte no-ops, automatic refresh,
committed errors/sticky retry and retained symbolic nodes. Three bridge
tests and twenty-four additional native/Rust JSON traps pass.

The unchanged native matrix repeats 2,232 scenarios ten times (22,320 repeated
comparisons). It retains 23,340 complete ordered rows/pass. The independent
numeric model checks 183,328 fields: all events and sixteen of nineteen state
fields. SMT/hash/depth remain exact native regressions beyond that model;
Rust diff compares every field. Both fixtures retain the same finite variable
anchor. The existing concrete-register-variable setter updates physical and
symbolic state together without discarding symbolic ownership. No unanchored
variable/full-owner lifetime equivalence follows from this fixture.

All 49 retained adapters rebuild and freshly match 86,166 native/Rust cases.
The measured map has 50 adapters/88,739 cases with unchanged source pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
815 tests and debug/release builds pass. Scenario timing is 231.749 us native
versus 39.671 us Rust (5.84x), including setup/JSON/observations/bridge costs,
with a ship verdict. No direct LEA, ARM execution or application speed claim.
[Validation](lea-segment-integration/validation.json).

Preservation: The initial 6,049 files retain their boundary through 6,042
unchanged files and seven exact before-images. Cargo adds only this verification
package; existing lock entries, production manifests, frozen plans/recordings,
generated files, source locks, pinned native source/binaries and historical
evidence retain their bytes. Older verifiers are not resealed.
[Audit](lea-segment-integration/AUDIT.md).

Consequences: Stop after this completed approved unit. No original binding
activation or next-unit work. The public low-level reader helper gains a
validity argument; both workspace callers are adapted, and external direct
callers must supply it. Broader metadata validity/decorations/modes, active
lifecycle/donor routing, BasicBlock simplification, ARM execution/IR, solver
and LLVM remain separate. Existing borrow-conflict, invalid-metadata,
allocation/ID-overflow, cyclic-graph and unbounded-recursion boundaries remain.
The whole-library migration is incomplete.


## ADR-096: Plan current-CPU base/index validity for LEA construction

Status: native planning completed (2026-11-24); implementation awaits approval.
Claim `codex-lea-register-validity-plan-2026-11-24`.

Context: The user requested continuing rust-anything after completed ADR-095.
Native LEA width selection and read decisions use the current CPU's validity
predicate, whereas the shared Rust builder only excludes INVALID base/index
IDs. Real foreign ARM metadata can select an incorrect width and enter a
reader that native skips. This leaf needs no donor routing or active-owner
replacement design. [Primary-source contracts](research/lea-register-validity-contracts.md).

Decision: Prepare [one concrete plan](lea-register-validity-plan.md). Replace
the reader helper's segment-only flag with a small documented
LeaRegisterValidity value with named base/index/segment fields. Both existing
callers compute them through CPU metadata lookup without reads. Use base/index
validity for width and reader selection. Preserve PC-relative width priority,
invalid-index subtraction structure, actual zero nodes, default one-bit
displacement, valid decorations, segments, symbolic ownership, force,
publication and callback suppression/error/retry behavior. Ordinary public
registry/Context/scoped entry points keep their signatures; direct helper
users must adapt. No production dependency, unsafe code, lifecycle policy
or source activation is proposed.

Evidence: The new pinned native observer and independent source-derived
numeric model match 2,724 scenarios repeated ten times (27,240 deterministic
comparisons). Every pass retains 25,054 complete ordered rows and checks
212,482 fields: all event/status rows and the first sixteen fields of every
nineteen-field state row. SMT text/hash/depth remain complete unprojected
native regression fields outside the independent model. Future Rust diff
must compare them too. Six valid JSON variants and 123 malformed requests
freeze 2,853 future bridge inputs without normalization, tolerance or waivers.

The matrix includes both targets, real foreign/absent base/index fields,
AArch64 narrow controls, explicit/default displacement, PC/subtraction flags,
Context/engine force overloads, zero/nonzero/max addresses, selected valid
segments, concrete/symbolic base/index/segment roots, variable updates,
applicable callback failures and sticky retry, one/two memory refresh hooks,
and every subbyte width. Invalid physical snapshots use the fixture's
explicit guarded zero sentinel. Variable cases explicitly retain a node;
they do not prove unanchored metadata or full engine/graph lifetimes.
The canonical default displacement is one bit, so the source's zero-width
GPR fallback is not measured. Arbitrary metadata and all decoration/mode
combinations remain separate.

Analyzer start_here is lea_register_validity.py: one adapter package, wave 0,
ready/readiness 87, PyO3, no keep/blocked units or external dependencies.
Its fixed-tuple indexing, schema-set membership and strict integer risks
were inspected. This analyzes a verification seam rather than the entire
C++ library. Existing verification-only PyO3/stdlib JSON is sufficient;
production must remain binding-free and independent of the native/model
adapter.

All 50 retained adapters rebuild and freshly match 88,739 native/Rust cases.
The measured map preserves recording source pins. Workspace fmt, locked
offline all-target check, warnings-denied Clippy, 815 tests and debug/release
builds pass. All 6,159 initial files retain their boundary through 6,156
unchanged files and three exact documentation before-images. Production,
Cargo, prior recordings/generated files, source locks, selected DLLs and
historical evidence retain their bytes. Prior verifiers are not resealed.
[Validation](lea-register-validity-planning/validation.json).

Consequences: Wait for approval of the concrete plan and first unit before
bridge generation, recording or production edits. No new Rust gate, diff,
benchmark, shadow or activation is claimed. Whole-library migration remains
incomplete. Active lifecycle replacement, donor callback routing, BasicBlock
simplification, broader metadata/decorations/modes, ARM execution/IR, solver
and LLVM remain separate. Existing allocation/ID-overflow, borrow-conflict,
cyclic-graph and unbounded-recursion boundaries remain unchanged.


## ADR-097: Implement current-CPU base/index validity for LEA construction

Status: completed (2026-11-24), claim `codex-lea-register-validity-2026-11-24`.
The user explicitly approved the concrete ADR-096 implementation plan.

Context: The prior builder treated every non-INVALID base/index ID as valid,
where native uses the current CPU's membership predicate. Canonical foreign
ARM metadata could therefore select the wrong width or dispatch an unwanted
read. ADR-096 froze the bounded native behavior and numeric-model boundary.

Decision: Add documented LeaRegisterValidity with named base/index/segment
fields, replacing the shared reader helper's segment-only boolean. Its plain
registry and owning Context callers compute membership through existing CPU
metadata lookup without concrete reads. Use base/index flags for width and
reader decisions. Preserve real zero nodes, PC-relative width priority,
invalid-index subtraction structure, one-bit default displacement, segments,
valid decorators, symbolic ownership, staged callbacks, force/publication
and failure/retry. Direct helper users must pass the new value; ordinary
registry/Context/scoped entry signatures stay intact. No new production
dependency, unsafe code, callback/lifecycle policy or source activation.
[Checkpoint](lea-register-validity-unit/CHECKPOINT.md).

Evidence: All 3,064 native/Rust cases match exactly, including every one of
2,853 frozen inputs. Recording and fingerprinting preceded production edits;
the reference differs from the frozen adapter only in DLL location. No
recording, normalization, tolerance or known-difference waiver was changed.
Gate passes 12/12 and four generated shadow modes have zero mismatches.
Nine binding-free tests cover direct registry and owning/scoped entry paths
across both targets, foreign/absent skips, narrow width and PC priority,
force, zero/nonzero addresses, default displacement and actual subtraction
structure, selected segments, committed mutation and sticky retry, one/two
memory refreshes, retained symbolic roots, seven subbyte widths and valid
width-mismatch failure. Three bridge tests and twenty-four additional JSON
traps pass. The original-override verifier uses this unit's generated
RUST_ANYTHING_UNIT_FERRITON_LEA_REGISTER_VALIDITY key; an inherited verifier
key was corrected without changing production, generated code or recordings.

The unchanged 2,724-scenario native matrix repeats ten times, retaining
25,054 complete ordered rows/pass and checking 212,482 source-derived
fields. The numeric model covers all events/status and sixteen of nineteen
state fields. SMT/hash/depth remain complete unprojected native regression
observations; exact Rust diff compares all fields. Both fixtures retain
explicit variable-node anchors. Invalid physical snapshots use guarded zero
sentinels. Default displacement is one bit; the source's zero-width/GPR
fallback and arbitrary metadata are not newly measured. Verification-only
PyO3/stdlib JSON remains outside the production dependency closure.

All 50 retained adapters rebuild and freshly match 88,739 native/Rust cases.
The measured map has 51 adapters/91,803 cases with unchanged recording source
pins. Workspace fmt, locked offline all-target check, warnings-denied Clippy,
827 tests and debug/release builds pass. Scenario timing is 346.775 us native versus 38.467 us Rust (9.01x),
with a ship verdict. This includes fixture setup, malformed JSON, parsing,
serialization, observations and bridge costs; it establishes no direct
metadata/LEA method, ARM execution or application speed claim.
[Validation](lea-register-validity-integration/validation.json).

Preservation: The 6,242-file initial dirty boundary is retained through
6,235 unchanged files and seven exact approved before-images. Cargo adds only
the new verification package; existing dependency entries and production
manifests remain unchanged. Frozen planning, earlier recordings/generated
files, source locks, selected native/dependency DLLs, the pinned clean
checkout and source-aware gate tool are checked. Historical verifiers retain
their own boundaries and are not resealed.
[Audit](lea-register-validity-integration/AUDIT.md).

Consequences: Stop at this completed approved unit. No original-source
activation or next unit has started. Whole-library migration is incomplete.
Arbitrary metadata, all decoration/mode combinations, zero-width displacement,
full graph/engine/destructor lifetimes, active lifecycle/donor routing,
BasicBlock simplification, ARM execution/IR, solver and LLVM remain separate.
Existing allocation/ID-overflow, borrow-conflict, cyclic-graph and unbounded
recursion boundaries remain unchanged.


## ADR-098: Plan Context single-instruction disassembly integration

Status: native planning completed (2026-11-24); implementation awaits approval.
Claim `codex-context-disassembly-plan-2026-11-24`.

Context: The user requested continuing rust-anything after completed ADR-097.
Both CPU converters and shared Instruction data already exist, but ArmContext
has no in-place decoder entry. A final decoded snapshot cannot preserve the
native failure-time instruction writes, PC callback timing, saved ARM32
handle/live Thumb split, retained opcode tail or sticky branch/control flags.
[Primary-source contracts](research/context-disassembly-contracts.md).

Decision: Prepare [one concrete plan](context-disassembly-plan.md). Propose
ArmContext::disassemble(&mut self, &mut Instruction) -> Result<(), String>
and the matching CallbackContext delegate. Refactor existing CPU conversion
loops to expose std-only typed incremental updates without a graph/CPU Cargo
cycle. Existing CPU/snapshot APIs retain their results. Use the actual CPU
and IT state, callback-aware one-read PC fallback and native mutation order.
Preserve partial headers/operands on errors, AArch64's stored Thumb, opcode
tail, sticky flags, effect values and anchored expression/root identities.
No second CPU, new external production crate, unsafe code, activation or IR
execution is proposed. Reject size metadata above the allocated 16 bytes at
a documented safe Rust boundary; no native out-of-bounds equivalence claim.

Evidence: The new observer links to the unchanged pinned source build and
checks 2,500 scenarios (800 ARM, 800 Thumb, 800 AArch64, 100 unconfigured).
Ten repeat comparisons give 25,000 deterministic comparisons; each pass
retains 27,426 complete ordered rows and performs 306,134 counted source-
derived checks. Fresh/seeded/reused instructions include branches/returns,
loads/shift/extend/system/vector controls, empty/invalid/unsupported operands,
IT progression/nesting, zero/explicit/max addresses and PCs, mutating/failing
PC callbacks, sticky retry and decoding inside a native memory callback.
Seeded effects and expression roots query actual anchored identity.

The independent invariant model covers sequencing, PC mutation/suppression,
address/size/buffer rules, unchanged effects/expressions, early errors and
selected successful/sticky metadata. Complete decoded IDs/text/operands,
late-error metadata and hidden IT progression remain unprojected native
regression observations, not an independent Capstone implementation. All
fields must match a future Rust diff. Six valid JSON variants and 88 invalid
requests freeze 2,594 future bridge inputs. No normalization, tolerance or
known-difference waiver is introduced. Actual scoped Rust delegate coverage
requires binding-free tests after approval; the native fixture catches
operation failures inside the surrounding memory callback.

Analyzer start_here is context_disassembly.py, one adapter package, wave 0,
ready/readiness 87, PyO3; no keep/blocked units or external dependencies.
Schema membership, fixed tuple indexing, strict-int checks and JSON exception
risks were inspected. This analyzes the verification seam, not the C++ library.
Existing Capstone remains a partial fit (Rust 5.0.6, oracle 5.0.7); std typed
values and existing verification-only PyO3/JSON suffice for this unit.

All 51 retained adapters rebuild and freshly match 91,803 native/Rust cases;
the measured map preserves recording source pins. Workspace fmt, locked
offline all-target check, warnings-denied Clippy, 827 tests and debug/release
builds pass. All 6,349 initial files retain their boundary: 6,346 unchanged
in place and three exact tracking-document before-images. Production Rust,
Cargo, all prior recordings/generated files, selected native/dependency DLLs,
source locks, the clean source pin and historical evidence retain their bytes.
Historical verifiers are not resealed.
[Validation](context-disassembly-planning/validation.json).

Consequences: Wait for approval of this concrete plan and first unit before
bridge, recording or production edits. No new Rust gate/diff/benchmark/shadow
or activation is claimed. Opcode sizes above the physical buffer, arbitrary
metadata and complete opcode families, callback alias mutation of the same
suspended instruction, full graph/destructor lifetimes, active lifecycle/donor
routing, block/memory disassembly, ARM execution/IR, solver and LLVM remain
separate. Existing borrow-conflict, allocation/ID-overflow, cyclic graph and
unbounded recursion boundaries remain. Whole-library migration is incomplete.

## ADR-099: Implement Context single-instruction disassembly integration

Status: implemented and verified (2026-11-24).
Claim `codex-context-disassembly-2026-11-24`.

Context: The user approved the concrete ADR-098 unit. Existing CPU decoders
and shared Instruction values need an owning/scoped entry that preserves
native mutation order, callback timing and decoder state on failure.
[Approved plan](context-disassembly-plan.md) |
[Checkpoint](context-disassembly-unit/CHECKPOINT.md).

Decision: Add documented ArmContext::disassemble(&mut self, &mut Instruction)
-> Result<(), String> and the CallbackContext delegate. Refactor existing
ARM32/AArch64 conversion algorithms to emit std-only typed incremental
updates alongside their compatible legacy JSON outputs. Context lowers
updates through existing shared operands; no second CPU or final-snapshot
replacement is used. Architecture and empty-opcode guards precede operand
clearing; zero address reads PC through callbacks once. Capture ARM32
decoder selection before the callback and use live Thumb afterward. Retain
partial headers/operands, IT progression, physical opcode tail, AArch64's
stored Thumb, positive sticky flags and untouched effects/expression/root
identities. Reject opcode size above 16 before slicing or mutation with a
documented safe Rust error, without probing native out-of-bounds behavior.

Record the native adapter before production edits and implement the actual
Context fixture in the generated crate's port.rs. Verification-only PyO3
and stdlib JSON preserve strict parsing; ordered snapshots retain full native
strings. Production manifests/dependencies remain unchanged. No new unsafe
code, source activation, IR execution or decoder-version upgrade is added.
Capstone remains a partial fit (Rust 5.0.6, oracle 5.0.7).

Evidence: All 2,805 pre-edit cases match exactly, including 2,594 frozen
planning inputs. Gate passes 12/12; four generated shadow modes replay all
cases without mismatches, and 24 additional transport traps match. Twelve
binding-free tests and four adapter tests pass. Two complete supplemental
native errors test an invalid first operand and failure after one appended
unknown register; they repeat ten times (20 comparisons) and match full Rust
snapshots separately from the generated diff/gate corpus.

The unchanged 2,500-scenario native matrix repeats ten times (25,000 exact
comparisons), retaining 27,426 complete rows and 306,134 source-derived
invariants/pass. The independent model covers sequencing/preservation/PC/
early-error rules; decoded IDs/text/operands, late errors and IT progression
remain complete unprojected native regression observations. Exact Rust diff
compares all fields and anchored identities. Finite fixture coverage does
not establish arbitrary opcodes/metadata or unanchored graph lifetimes.

All 51 retained adapters freshly match 91,803 native/Rust cases. The measured
map contains 52 adapters/94,608 cases with unchanged source pins. Workspace
fmt, locked offline all-target check, warnings-denied Clippy, 843 tests and
debug/release builds pass. Benchmark measurements include complete scenario
setup, JSON, observations and bridge costs, with no direct-method, ARM
execution or application speed claim.
[Validation](context-disassembly-integration/validation.json).
Scenario timing is 329.147 us native versus 267.777 us Rust (1.23x), with a
ship verdict.

Preservation: The 6,433-file initial dirty boundary is retained through
6,423 unchanged files and ten exact approved before-images. Cargo adds only
the new verification package; existing lock dependencies and production
manifests retain their bytes. Frozen planning, earlier cases/generated
bindings, native/source/dependency pins and historical verifiers retain
their bytes and boundaries. The initial new generated receipt is archived;
only mutable tool-cache entries are excluded from the immutable binding
receipt. No recording or binding hash is changed.
[Audit](context-disassembly-integration/AUDIT.md).

Consequences: Stop at this completed approved unit. No original-source
activation or next unit has started. Memory/block decoding, same-instruction
callback alias mutation, active lifecycle/donor replacement, full graph/
destructor lifetimes, ARM execution/IR, solver and LLVM remain separate.
Existing borrow-conflict, allocation/ID-overflow, cyclic-graph and unbounded
recursion boundaries remain. Whole-library migration is incomplete.

## ADR-100: Characterize count-bounded Context memory disassembly

Status: native planning complete (2026-11-24); concrete implementation and
explicit safe boundaries await approval.

Context: The user requested continuing with rust-anything after completed
ADR-099. The native count overload connects concrete memory callbacks and
verified in-place instruction decoding without requiring BasicBlock. Its
loop cursor differs from an instruction relabeled through zero-PC fallback.
Native Instruction copy omits Thumb initialization, and generic Rust area
reads do not preserve the address-overload contract under descriptor edits.

Decision: Prepare [one concrete unit](memory-disassembly-plan.md), claim
`codex-memory-disassembly-plan-2026-11-24` (planning done). Propose documented
ArmContext and CallbackContext disassemble_memory(address: u64, count: usize)
methods returning Result<Vec<Instruction>, String>. Reuse the actual CPU,
ADR-099 in-place decoder and captured-address callback byte helper. Preserve
architecture/count/reserve/defined-byte order, all 16 byte fetches, sparse
zero fill, mid-fetch mutations, high/wrapping u64 addresses, cursor versus
PC labels, selected/live Thumb, nested entry and per-kind sticky failures.
Keep prior APIs and production dependency entries unchanged.

The observer excludes returned native Instruction Thumb because the copied
bool is uninitialized; it never queries then normalizes it. Proposed Rust
uses Instruction::clone and existing ADR-029 copied-false policy. Require a
direct Rust test, with no native parity claim for that undefined field.
Capacity uses try_reserve_exact after architecture validation and returns
Context::disassemble_memory(): Unable to reserve instruction capacity. on
failure. That safe Rust diagnostic has no native allocator-message parity
claim; no hard count cap or memory-exhaustion probe is authorized.

Evidence: The source-pinned observer checks 3,468 scenarios, 1,076 for each
ARM/Thumb/AArch64 family and 240 unconfigured. Each has two attempts and ten
additional exact repeat comparisons, giving 34,680 comparisons, 84,841
ordered rows and 684,115 explicit source-derived checks/pass. The matrix
crosses sparse programs, counts 0/1/2/5, zero/high/wrapping addresses,
branch/return continuation, undefined tails/gaps, first/middle byte writes,
clear after precheck, memory/PC mode mutation and failures, descriptor
address edits, nested decode, owning/callback entry and Thumb IT retry.
Full defined instruction scalars, physical opcode tails and active/inactive
operands are observed. Successful decoded sizes feed some cursor checks;
complete IDs/text/operands, late decoder errors and hidden IT progression
remain unprojected native regression evidence outside the independent model.
Six valid JSON variants and 88 invalid requests freeze 3,562 future inputs.

Analyzer start_here is memory_disassembly.py, one adapter package, wave 0,
ready/readiness 87 and PyO3. No keep/blocked/external dependency entries
exist in this seam. All risk locations were inspected; this is verification
seam analysis, not whole-library coverage. Std/existing verified types
suffice; existing Capstone is a partial fit (Rust 5.0.6 versus oracle 5.0.7).
No external production dependency or unsafe code is proposed.

All 52 retained adapters rebuild and freshly match 94,608 native/Rust cases;
the measured map preserves recording pins. Workspace fmt, locked offline
all-target check, warnings-denied Clippy, 843 tests and debug/release builds
pass. All 6,563 initially tracked files retain their boundary: 6,560 unchanged
in place and three exact tracking-document before-images. Production/Cargo,
prior recordings/generated files, selected native/dependency binaries,
source pins and historical evidence retain their bytes. Old verifiers are
not resealed. [Validation](memory-disassembly-planning/validation.json).

Consequences: Await approval of this concrete plan, first unit and stated
safe boundaries before bridge, rust-anything recording or production edits.
No new Rust diff/gate/benchmark/shadow or activation is claimed. Custom
callback LEA/size mutations, arbitrary opcodes/metadata, BasicBlock/filter
and control-flow-stop overloads, active lifecycle/donor routing, complete
graph/destructor lifetimes, ARM execution/IR, solver and LLVM remain separate.
Whole-library migration remains incomplete.

## ADR-101: Implement count-bounded Context memory disassembly

Status: accepted and implemented (2026-11-24).

Context: The user explicitly approved ADR-100 and its safe copied-Thumb and
capacity boundaries. Claim `codex-memory-disassembly-2026-11-24` is done.
The frozen native count loop exposes callback ordering and retained decoder
state through a memory cursor that differs from zero-PC fallback labels.

Decision: Add ArmContext::disassemble_memory(address: u64, count: usize)
and the matching CallbackContext method, returning Result<Vec<Instruction>,
String>. Reuse the existing CPU, in-place decoder and captured-address byte
helper. Validate architecture, reserve capacity, precheck the first byte,
then perform all 16 ascending wrapping byte reads before fresh-instruction
decode and copy. Continue after branches/returns. Advance the original
memory cursor independently of PC labels. Errors discard the result vector
while retaining committed memory/CPU mutations, IT and sticky per-kind
callback suppression. No external production dependency or unsafe is added.

A minimal CallbackContext::clear_memory delegates to the existing owner
operation so characterized native clear-during-fetch callbacks are reachable
through the scoped API. Nineteen frozen mismatches exposed an existing
ARM32 AL inversion error. Add only `1 => 1`, matching pinned native source
arm32Cpu.cpp:852-853. Record its original bytes and rationale separately in
[scope-adjustment.json](memory-disassembly-integration/scope-adjustment.json);
recordings and historical verifiers remain unchanged.

Native copied Instruction Thumb is uninitialized and never queried by the
observer. Rust retains ADR-029 clone(false), with a direct binding-free test
and no native parity claim for this undefined field. try_reserve_exact
follows architecture validation and precedes memory access. Failure returns
Context::disassemble_memory(): Unable to reserve instruction capacity.
The approved safe Rust diagnostic does not claim native allocator-message
parity. A Rust-only usize::MAX test checks impossible capacity; no hard cap
or native exhaustion probe is introduced. Capstone remains a partial fit
(Rust 5.0.6 versus native 5.0.7).

Evidence: All 3,773 cases were recorded before production edits, including
all 3,562 frozen planning inputs. Exact diff is 3,773/3,773; gate 12/12 and
four shadow modes have zero mismatches. Fifteen binding-free tests, four
adapter tests and 24 additional transport traps pass. The unchanged native
matrix repeats 3,468 scenarios ten times (34,680 exact comparisons), with
84,841 complete defined ordered rows and 684,115 source-derived checks/pass.
Some cursor checks use native decoded sizes; complete IDs/text/operands,
late errors and hidden IT progression remain unprojected native regressions,
not an independent Capstone model. Finite fixtures do not prove arbitrary
opcode or lifecycle behavior.

All 52 retained adapters freshly match 94,608 native/Rust cases. The new
measured map has 53 adapters/98,381 cases, preserving original source pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
862 tests and debug/release builds pass. Scenario benchmark is 201.785 us
native versus 111.605 us Rust (1.81x), with a ship verdict. This includes
fixture setup, JSON, observations and bridge; no direct API or application
speed claim is made. [Checkpoint](memory-disassembly-unit/CHECKPOINT.md) |
[Validation](memory-disassembly-integration/validation.json).

Preservation: The initial 6,648 tracked/untracked-file dirty boundary is
retained through 6,641 unchanged files and seven exact before-images.
Cargo adds only the new verification package, reusing existing dependencies.
Frozen planning, original C++, prior recordings/generated bindings, native/
dependency/source pins and historical verifiers retain their bytes and
boundaries. No recording waiver, tolerance or original-source activation
is introduced. [Audit](memory-disassembly-integration/AUDIT.md).

Consequences: Stop after this approved unit; next-unit work needs separate
user direction. BasicBlock/filter/control-flow-stop overloads, custom
callback LEA/size edits, arbitrary opcodes/metadata, active lifecycle/donor
replacement, full graph/destructor lifetimes, ARM execution/IR, solver and
LLVM remain separate. Existing borrow-conflict, allocation/ID-overflow,
cyclic-graph and recursion boundaries remain. Whole-library migration is
incomplete.

## ADR-102: Characterize the standalone native BasicBlock value container

Status: native planning complete (2026-11-24); concrete implementation and
explicit safe boundaries await approval.

Context: The user requested continuing with rust-anything after completed
ADR-101. BasicBlock is an independent native value container and a prerequisite
for the remaining Context block/filter/control-flow-stop overloads. The
Python BasicBlock wrapper copies its instruction list and cannot characterize
the C++ live vector reference. Native Instruction copy construction omits
Thumb initialization; native assignment retains initialized destination Thumb,
which also affects vector assignment and erase.

Decision: Prepare [one concrete unit](basic-block-plan.md), claim
`codex-basic-block-plan-2026-11-24` (planning done). Propose a documented,
std-only public BasicBlock beside verified Instruction in the shared
binding-free foundation, with copied vector construction, clone/assignment,
add/remove, live instruction access, count/endpoints and Display. Preserve
constructor versus append address rules, u64 wrapping, full-u32 size
metadata, invalid-remove false, erase without rebasing, exact empty endpoint
errors and newline-joined printing. Value payloads remain independent;
anchored AST/expression handles remain shared. No new external production
dependency or unsafe is needed.

Use Instruction::assign_from for overlapping assignment slots and each
erase shift, then truncate/pop as appropriate. Plain Vec::remove would move
source Thumb into destination slots and fail defined native behavior.
New copies follow ADR-029's deterministic false policy. Native copied Thumb
is never queried; initialized-slot tests explicitly reserve capacity and
initialize every queried slot before operations. Native reallocated copies
have no defined Thumb parity. External operations through instructions_mut
follow Rust Vec move semantics, without C++ vector capacity/assignment/Thumb
parity. Approval of implementation must explicitly include these safe
boundaries. Native self-alias add is characterized; Rust callers copy a
member to a local value before mutable entry to satisfy borrowing rules.

Evidence: 1,146 scenarios, 382 each for ARM32/Thumb/AArch64 seeded fixture
contexts, repeat ten additional times (11,460 exact comparisons). One pass
retains 17,766 complete defined rows and performs 59,022 explicit
source-derived checks. Every operation family meets every address and size
pattern in a coverage-selected matrix, not a complete Cartesian product.
The model checks source-derived container transitions and initialized Thumb;
native seed operand/effect metadata remains regression input. Six equivalent
JSON variants and 68 invalid requests freeze 1,220 future bridge inputs.
No recorded result or native field is normalized to hide a difference.

Analyzer start_here is basic_block.py, one adapter package, ready wave 0,
readiness 87, priority 65 and PyO3. Its risk locations were inspected.
There are no keep/blocked or external-dependency entries in this seam.
Existing std and Instruction cover the proposed production type; Capstone
remains partial for later decoding but is not called by the container.
Source research cites pinned native C++, the shared Rust implementation and
the fingerprinted installed MSVC vector header.

Preservation: All 6,758 entry files retain their boundary through 6,755
unchanged files and three exact tracking-document before-images. The entry
ADR-101 dirty production/Cargo work remains preserved. Original source/
dependency pins, prior recordings/generated files and historical evidence
retain their bytes; old verifiers are not resealed. A fresh recording-pin
map check on ADR-101 mirrors retains 53 adapters/98,381 cases; its last diffs
and workspace tests are historical. Only the new native observer/model,
analyzer, map pin check and preservation audit ran. There are no new Rust
code/Cargo changes to justify repeating previous workspace tests.
[Validation](basic-block-planning/validation.json).

Consequences: Await approval of the concrete plan, first unit and safe
Thumb/raw-Vec boundaries before bridge, rust-anything record or production
edits. No new Rust diff, gate, benchmark, shadow or activation is claimed.
Context block/filter/control-flow-stop decoding, full graph/destructor
lifetimes, active lifecycle/donor routing, custom callback LEA/size edits,
ARM execution/IR, solver and LLVM remain separate. No allocator exhaustion,
native allocation error, stream-manipulator/flush or arbitrary graph-payload
parity is inferred. Whole-library migration remains incomplete.

## ADR-103: Implement the standalone BasicBlock value container

Status: accepted and implemented (2026-11-24).

Context: The user explicitly approved the concrete ADR-102 plan, including
its Thumb and raw mutable Vec boundaries. Claim
`codex-basic-block-2026-11-24` is done. The native class is an independent
container prerequisite for later Context block/filter disassembly overloads.

Decision: Add documented BasicBlock next to verified Instruction in the
shared binding-free foundation. Implement new/default, copied vector
construction, clone/clone_from/assignment, add/remove, live instruction
access, count/endpoints and Display. Constructor copying retains arbitrary
addresses; append rebases only a new non-first copy to the prior next address.
Preserve wrapping u64 arithmetic, full-u32 size metadata without decoding,
invalid-remove false, erase without rebasing, exact native empty endpoint
diagnostics and LF-joined printing without a trailing LF. Copied value
payloads are independent; AST/expression handles retain shared identities.

Assignment calls Instruction::assign_from on overlap slots, clones a new
suffix and truncates excess slots. Remove assigns successors into preceding
slots then pops, preserving initialized destination Thumb. New copies use
ADR-029 false; Rust Vec growth retains initialized existing values where
native reallocated copied Thumb is uninitialized. The native observer never
queries that undefined field. Dedicated native rows query only explicitly
initialized, non-reallocated slots. External instructions_mut Vec operations
follow the approved Rust move/allocation boundary without C++ vector
Thumb/capacity equivalence. Native member-alias add uses a local Rust copy;
native self-assignment is represented as its no-op without impossible
simultaneous safe-Rust aliases. No production dependency or unsafe is added.

Evidence: All 1,431 cases were recorded before production edits and include
every frozen ADR-102 input (1,220). Exact diff passes 1,431/1,431 and gate
passes 12/12. Four shadow modes have zero mismatches; 24 additional transport
traps match. Twelve binding-free tests establish public APIs, exact errors,
copy/assignment/erase Thumb, Vec growth/raw moves, zero/full-u32 sizes,
wrapped/high addresses, independent immediate/scalar edits, shared graph
handles and Unicode printing. Two adapter tests cover strict typing and
full-width fixture behavior. No recording, tolerance or waiver changes.

The unchanged native planning matrix repeats 1,146 scenarios ten times:
11,460 exact comparisons, 17,766 complete defined rows and 59,022 explicit
source-derived checks/pass. The independent model derives container
transitions; full seed operand/effect metadata is native regression input
rather than an independently implemented graph model. Every defined final
row remains in exact comparison without projection. The gate scans the
adapter, which catches native endpoint errors; direct tests and frozen cases
also reach both exact diagnostics. Locked offline workspace checks cover
the root lockfile despite the unit-local gate warning.

All 53 retained adapters freshly match 98,381 native/Rust cases; the measured
map has 54 adapters/99,812 cases and unchanged source-hash receipts.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
876 tests and debug/release builds pass. Final isolated scenario timing is
848.112 us native versus 724.562 us Rust (1.17x), with a ship verdict. Setup,
JSON, observations and bridge overhead are included; no direct-method or
application-speed claim is made. An initial concurrent measurement is
archived separately; final timing was measured after replay completed.
[Checkpoint](basic-block-unit/CHECKPOINT.md) |
[Validation](basic-block-integration/validation.json).

Preservation: The 6,785-file entry dirty boundary is retained through 6,778
unchanged files and seven exact before-images. The entry six-file allowlist
is preserved unchanged; a separate documented extension covers the
skill-required glossary entry, checking its original bytes against the
entry baseline. Cargo adds only the new verification package and workspace
membership, reusing existing dependencies. Frozen ADR-102 planning, prior
recordings/generated files, original C++, native/source/dependency pins and
historical verifier boundaries retain bytes. The first actual gate console
result and tool-persisted diff are archived with source fingerprints so
unchanged checks need not be repeated solely to capture a file; ordinary
reproduction performs fresh build/diff/gate. No activation occurs.
[Audit](basic-block-integration/AUDIT.md).

Consequences: Stop at this completed approved unit. No next unit has
started. A separately planned Context in-place block-disassembly overload
is proposed next; memory filter/control-flow-stop decoding, full graph/
destructor lifetimes, active lifecycle/donor routing, custom callback LEA/
size edits, ARM execution/IR, solver and LLVM remain separate. No native
allocation-exhaustion/message, stream formatting-state/flush, null stream
pointer or arbitrary graph-lifetime parity is inferred. Existing Capstone
remains partial but is not used by this container. Whole-library migration
remains incomplete.

## ADR-104: Characterize Context in-place BasicBlock disassembly

Status: native planning complete (2026-11-25); concrete implementation
awaits approval.

Context: The user requested continuing with rust-anything after completed
ADR-103. Verified BasicBlock and single-instruction Context decoding now
cover the dependencies of the native in-place block overload. Its cursor
and error order differ from rebuilding a block from memory or advancing
using a decoded instruction's final PC-fallback label.

Decision: Prepare [one concrete unit](block-disassembly-plan.md), claim
`codex-block-disassembly-plan-2026-11-25` (planning done). Propose documented
owning/scoped disassemble_block(&mut BasicBlock, u64) methods in the existing
binding-free Context. Guard architecture before examining an empty block.
Iterate live instructions, assign the caller cursor, use the current CPU's
existing in-place decoder, and wrapping-add decoded size to the local cursor.
Do not derive it from next_address, stop at control flow or fetch opcodes
from concrete memory. Preserve partial failures, untouched suffixes, retry,
effects/graph identities, initialized Thumb and live CPU/callback/IT state.
No new external production dependency or unsafe is proposed.

Retain the existing per-visited safe size guard after the current element's
cursor assignment; do not prevalidate an entire block. Native overreads are
not inputs. Explicitly initialized native live slots make Thumb observable
without reading copied uninitialized fields; in-place Rust decoding must
not apply clone(false) to existing slots. Scoped callbacks may decode a
separate block. Same suspended block/element alias mutation, active CPU
lifecycle/donor routing and arbitrary callback opcode/LEA/size edits remain
outside this proposed bounded unit. Existing Vec, graph/borrow and dependency
boundaries retain their accepted scope.

Evidence: All 1,383 native scenarios equal complete source-derived outer-loop
compositions of native single-instruction decoding. Ten further repeats give
13,830 exact comparisons. One pass retains 36,213 complete ordered rows and
performs 101,766 explicit Python source-derived checks. Six equivalent JSON
variants and 88 invalid requests freeze 1,477 future bridge inputs. Coverage
spans four architecture states, eleven program shapes, six cursor starts,
five callback actions, three entry routes, seeded/bare payloads and
explicit/default native arguments. It is coverage-selected rather than
fully Cartesian. Full decoded operands/IDs/text, late failures and hidden IT
remain native regression observations; both decomposition paths share the
native decoder. No row is projected or masked.

Analyzer selects block_disassembly.py as start_here, one ready wave-0
adapter with PyO3, readiness 87 and priority 66. Its listed tuple-index,
key-set and strict-type risks were inspected. There are no keep/blocked or
external dependency entries in this seam. Production uses existing core
types/std. Existing Capstone remains partial (Rust 5.0.6/native 5.0.7), so
bounded exact replay is required rather than an arbitrary-byte promise.
[Primary-source research](research/block-disassembly-contracts.md).

Preservation: The 6,897-file entry dirty boundary is retained through 6,894
unchanged in-place files and three exact document before-images. Existing
ADR-101/ADR-103 Rust/Cargo changes remain untouched. A fresh recording-pin
map check retains 54 adapters/99,812 cases using ADR-103 mirrors without
altering receipts or historical verifiers. Prior diffs, gates, workspace
tests and benchmarks remain historical. Only the new native composition/
repeats/invariants, analyzer, map-pin check and preservation audit ran.
[Validation](block-disassembly-planning/validation.json) |
[Audit](block-disassembly-planning/AUDIT.md).

Consequences: Await approval of this concrete implementation unit and its
explicit boundaries before bridge/record/production changes. No new Rust
diff, gate, benchmark, shadow or source activation is claimed. Memory
filter/control-flow-stop overloads, full graph/destructor lifetimes, ARM
execution/IR, solver and LLVM remain separate. Whole-library migration
remains incomplete.

## ADR-105: Implement Context in-place BasicBlock disassembly

Status: accepted and implemented (2026-11-25).

Context: The user explicitly approved ADR-104's concrete plan and explicit
boundaries. Claim `codex-block-disassembly-2026-11-25` is done. BasicBlock
and single-instruction decoding already exist; this unit adds their native
in-place orchestration without memory fetch or instruction execution.

Decision: Add documented owning/scoped disassemble_block(&mut BasicBlock,
u64) methods to the shared binding-free Context. Validate architecture before
an empty block, iterate live stored values, assign the caller cursor before
decoding through the actual existing CPU, then wrapping-add decoded size to
the local cursor. Preserve zero-cursor PC fallback as an instruction-label
change, independent of subsequent cursor advancement. Branch/return/control
flow does not stop the loop, and physical PC does not advance automatically.

Preserve successful prefix writes, current partial mutations and assigned
cursor, untouched suffixes and retry, actual CPU IT/PC/live mode, callback
effects/reentry/sticky suppression, initialized slot Thumb, opcode tails,
retained effects and graph owners. Do not clone/replace Instructions or a
Context. Apply the existing safe oversized-metadata guard only when an
element is visited, after its cursor assignment. Native overreads remain
excluded; no whole-block prevalidation is introduced. Native queried Thumb
belongs to explicitly initialized live slots after vector growth, without
subsequent copies/reallocation. Existing copied-false policy does not clear
in-place values. Scoped callbacks may decode separate blocks; alias mutation
of the same suspended block/element and active lifecycle/donor replacement
remain outside this unit. No production dependency or unsafe is added.

Evidence: All 1,688 cases were recorded before production edits and include
all 1,477 frozen ADR-104 inputs. Exact diff passes 1,688/1,688, gate 12/12,
four clean shadows and 24 additional transport traps. Sixteen binding-free
tests establish cursor/fallback/wrapping, architecture/empty/error precedence,
partial mutation and suffixes, per-visited size safety, live mode and Thumb,
effect/root identities, direct/scoped suppression and shared IT/nested state.
Two bridge tests establish strict JSON typing/duplicate keys and full sticky
PC-error/retry observations. No recording, tolerance or waiver changes.

The unchanged native matrix rechecks 1,383 complete single-decoder compositions
and ten further repeats (13,830 exact comparisons), retaining 36,213 ordered
rows and 101,766 Python source-derived checks/pass. Both native paths share
the CPU decoder; decoded metadata, late failures and hidden IT remain full
native regression observations rather than an independent decoder. No final
row is projected or masked. The gate scans the catching adapter; direct tests
and frozen cases also reach exact native core/callback errors. Locked offline
workspace commands check root Cargo.lock despite the unit-local gate warning.

All 54 retained adapters freshly match 99,812 native/Rust cases; the measured
map has 55 adapters/101,500 cases with unchanged source-hash receipts.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
894 tests and debug/release builds pass. Isolated scenario timing after
replay is 686.954 us native versus 582.097 us Rust (1.18x), with a ship
verdict. Fixture setup, JSON, observations and bridge costs are included;
no direct API or application-speed improvement is inferred.
[Checkpoint](block-disassembly-unit/CHECKPOINT.md) |
[Validation](block-disassembly-integration/validation.json).

Preservation: The 6,922-file entry dirty boundary is retained through 6,915
unchanged files and seven exact before-images. Prior uncommitted production/
Cargo work remains intact. Cargo adds only the new verification package and
workspace membership using current dependencies. Frozen planning, earlier
recordings/generated bindings, original C++, source/dependency pins and
historical verifier boundaries retain bytes. Actual first diff/gate results
are archived with compiled-source fingerprints; ordinary reproduction runs
fresh checks. Generated shadow/binding receipts remain separate from runtime
caches. No source activation occurs.
[Audit](block-disassembly-integration/AUDIT.md).

Consequences: Stop at this completed approved unit. No next-unit work has
started. Memory disassembly stopping after control flow and mutable-filter
overloads require separate plans. Custom callback opcode/LEA/size edits,
active lifecycle/donor routing, full graph/destructor lifetimes, arbitrary
opcodes, allocation exhaustion, ARM execution/IR, solver and LLVM remain
separate. Existing Capstone remains a partial dependency fit. Whole-library
migration is incomplete.

## ADR-106: Characterize memory disassembly stopping after control flow

Status: native planning complete (2026-11-25); concrete implementation and
explicit safe boundaries await approval.

Context: The user requested continuing with rust-anything after completed
ADR-105. Verified count-bounded memory decoding, BasicBlock and in-place
Context decoding cover this overload's dependencies. The native one-address
overload returns a BasicBlock after including the first control-flow
instruction, with full terminal-byte fetching and persistent CPU state.

Decision: Prepare [one concrete unit](control-flow-disassembly-plan.md), claim
`codex-control-flow-disassembly-plan-2026-11-25` (planning done). Propose
documented owning/scoped disassemble_until_control_flow(u64) returning
Result<BasicBlock, String>. Guard architecture first, test the cursor's
defined start, fetch all sixteen bytes with captured wrapping addresses,
decode using the actual CPU, append a copy preserving its label, advance
the original wrapping cursor, then include/stop at the control-flow flag.
Undefined next starts return a completed prefix. Do not follow targets,
execute instructions, stop on branch alone or derive the cursor from a
zero-PC-fallback label. Direct BasicBlock vector appends avoid add's rebasing.
No new external production dependency or unsafe is proposed.

Fetch/decode errors return no partial block but retain memory/PC/mode,
callback effects, sticky suppression, nested state and hidden IT. Successful
control-flow stop also retains pending IT. Reuse captured-address reads,
incremental decoder updates and actual owner/scoped callback state.

Native copied Thumb is undefined and never queried. Rust uses existing
ADR-029 clone(false), verified directly without native parity for that
field. Propose try_reserve(1) after successful decode and before append,
with the documented Rust capacity diagnostic; no count cap, exhaustion
probe, exact allocation count or native allocator-message equivalence.
Internal clone allocations retain their existing standard behavior. Mutable
filters, suspended internal-result alias mutation, active lifecycle/donor
routing and custom callback opcode/LEA/size edits remain separate.

Evidence: All 4,306 native scenarios equal complete source-derived outer-loop
compositions of native byte reads and single-instruction decoding. Ten
additional repeats yield 43,060 exact comparisons. One pass retains 215,104
complete ordered rows and performs 436,777 Python source-derived assertions.
Six JSON variants and 67 invalid requests freeze 4,379 future bridge inputs.
Coverage spans seventeen programs, five cursor boundaries, thirteen callback
modes and three entry routes, with two calls and follow-up probes per case.
The matrix is selected rather than fully Cartesian. No final row is masked.

Python checks successful-result cursor/fetch/stop/block rules, observed
callback sequencing, sparse memory, live PC/mode, suppression and retries.
Captured-buffer/termination checks apply to successful outer results;
callback counts are conditional on observed callbacks. Dispatch completeness,
decoded fields, late failures and hidden IT remain complete native regression
evidence. Both native paths share the same CPU decoder; no independent
decoder claim. [Model review](control-flow-disassembly-planning/MODEL-REVIEW.md).

Analyzer selects control_flow_disassembly.py as start_here: one ready wave-0
PyO3 adapter, readiness 87, priority 66, no keep/blocked/external-dependency
entries in this seam. Listed risk sites were read. Current binding-free
cores/std suffice. Capstone remains partial (Rust 5.0.6/native 5.0.7), so
bounded exact replay is required instead of arbitrary-byte equivalence.
[Research](research/control-flow-disassembly-contracts.md).

Preservation: The 7,037-file entry dirty boundary retains 7,034 unchanged
in-place files and three exact tracking-document before-images. Existing
production/Cargo, previous cases/generated bindings, original C++ and
historical verifier boundaries retain bytes. A fresh retained recording-pin
map check keeps 55 adapters/101,500 cases using ADR-105 mirrors. Prior Rust
diff/gate/workspace/benchmark results remain historical. This checkpoint runs
only the new native observer/composition/repeats/invariants, analyzer,
retained map-pin check and preservation audit.
[Validation](control-flow-disassembly-planning/validation.json) |
[Audit](control-flow-disassembly-planning/AUDIT.md).

Consequences: Await approval of this concrete implementation unit and its
copy/capacity boundaries before bridge/record/production changes. No new
Rust diff/gate/benchmark/shadow or source activation is claimed. Mutable
filters, full graph/destructor lifetimes, ARM execution/IR, solver and LLVM
remain separate. Whole-library migration remains incomplete.


## ADR-107: Implement memory disassembly stopping after control flow

Status: accepted and implemented (2026-11-25).

Context: The user explicitly approved ADR-106's concrete plan and safe
copy/capacity boundaries. The claim is complete for this one bounded unit.

Decision: Owner/scoped disassemble_until_control_flow(u64) returns a BasicBlock after
including the first control-flow instruction. Guard architecture before
undefined starts, fetch all sixteen bytes, decode using the actual CPU,
append cloned values without label rebasing and advance the original wrapping
u64 cursor. Do not derive it from PC-fallback labels or use BasicBlock::add.
Errors return no partial block but retain Context/memory/callback/IT state;
successful stop also retains pending IT. No instruction executes or target
is followed. Native copied Thumb is never read; Rust uses ADR-029 false.
Fallible one-slot growth follows decode and precedes append, with the
approved Rust capacity error, no hard cap and no native exhaustion claim.

Evidence: All 4,590 recorded cases match, including all 4,379 frozen inputs. Gate
passes 12/12, four shadow modes have zero mismatches, 18 binding-free tests,
three bridge tests and 24 extra transport traps pass. The unchanged native
matrix rechecks 4,306 complete compositions and ten further repeats (43,060
comparisons), retaining 215,104 ordered rows and 436,777 Python assertions/pass.
Both native paths share the decoder; full dispatch, decoded fields, late
failures and hidden IT remain regression evidence. Python captured-buffer/
termination checks apply to successful results and callback counts depend
on observed callbacks, as specified in ADR-106 MODEL-REVIEW.md.

All 55 retained adapters freshly match 101,500 native/Rust cases. The measured
map has 56 adapters/106,090 cases and unchanged recording source pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
915 tests and debug/release builds pass.

Isolated scenario timing is 323.130 us native
versus 204.473 us Rust (1.58x),
including fixture setup, JSON, observations and bridge. No direct API or
application-speed improvement is inferred.

Benchmark verdict: Ship it: every function is faster in Rust, call included.

[Checkpoint](control-flow-disassembly-unit/CHECKPOINT.md) |
[Validation](control-flow-disassembly-integration/validation.json) |
[Preservation](control-flow-disassembly-integration/AUDIT.md) |
[Measured map](control-flow-disassembly-integration/PORT_MAP.md).

Preservation: The 7,063-file dirty entry boundary retains 7,056 unchanged in-place files
and seven exact before-images. Cargo adds only the verification package;
production stays binding-free with unchanged dependencies. Frozen planning,
prior cases/generated bindings, original C++, source/dependency pins and
historical verifier boundaries retain bytes. No tolerance, waiver or source
activation occurs.

Consequences: Stop at this completed approved unit; no next-unit work has started.
The mutable memory-filter overload needs a separate native plan. Suspended
result/current-instruction alias mutation, active lifecycle/donor routing,
custom callback opcode/LEA/size edits, full graph/destructor lifetimes,
arbitrary opcodes, ARM execution/IR, solver and LLVM remain separate.
Load rust-anything next; whole-library migration remains incomplete.


## ADR-108: Characterize mutable-filter memory disassembly

Status: native planning complete (2026-11-25); implementation and explicit
nullable-filter/copy/capacity boundaries await approval.

Context: The user requested rust-anything continuation after completed
ADR-107. Verified memory reads, in-place single decoding, BasicBlock and
scoped Context cover the native mutable-vector overload's dependencies.
Primary-source code contradicts the header's filter-polarity wording.

Decision: Prepare [one concrete unit](filter-disassembly-plan.md), claim
`codex-filter-disassembly-plan-2026-11-25` (planning done). Propose documented
owner/scoped disassemble_with_filter(address, Option<&mut F>), with
F: FnMut(&mut CallbackContext, &mut Vec<Instruction>) -> Result<bool, String>.
Validate architecture before nullable-filter rejection; preserve exact
native diagnostics. Fetch sixteen captured bytes at each defined cursor,
decode through actual CPU, append a clone, advance the independent wrapping
cursor by the temporary decoded size, then invoke the live vector filter.
True stops; false continues regardless branch/control flags. Vector edits
including zero/full-u32 size do not redirect that cursor or invoke decoding.
Final BasicBlock construction copies all filtered values without rebasing.

Preserve both copy boundaries with ADR-029 clone(false), including when
filter explicitly initializes a working Thumb flag. Native copied Thumb
remains undefined and is never read. Rust raw Vec edits retain existing
move/allocation semantics. Propose fallible top-level reservations for both
working append and final return-vector copy, with exactly
`Context::disassemble_with_filter(): Unable to reserve instruction capacity.`
Nested clone allocations/filter Vec requests retain standard behavior;
capacity/allocation counts and native exhaustion diagnostics are not claimed.
There is no cap, timeout or successful truncation.

Errors return no partial block, retaining memory/PC/mode/IT, filter external
state and callback suppression. Direct filter calls create no callback
suppression scope. Caught errors permit entry cleanup; escaping memory/
register callback errors leave that kind sticky. Separate-vector nested
count/stop/filtered decoding uses the actual owner without unsafe.

Evidence: All 3,423 native scenarios equal complete separately written
outer-loop compositions. Ten further repeats yield 34,230 comparisons;
one pass retains 155,597 ordered defined rows and performs 341,871 Python
assertions. Six equivalent transports and 78 invalid requests freeze 3,507
future inputs. Coverage selects seventeen programs, five cursor boundaries,
thirteen callback modes, five entry routes and twenty-four filter modes,
with two calls and probes. The matrix is not fully Cartesian.

Python models complete defined vector transitions, cursor isolation,
true-stop polarity, nullable/error precedence, display/endpoints, sparse
memory, live PC/mode and sticky suppression/escaping diagnostics. It checks
16 enabled or 0 suppressed outer-fetch callback rows before each successful
filter invocation. Filter 3/routes 0-2 additionally use the retained captured-
byte/address checker. General captured bytes, late incomplete failures and
nested decoder/IT outputs remain full native regression evidence. Both
native compositions share decoder/filter/serializers; no final row is masked.
[Model review](filter-disassembly-planning/MODEL-REVIEW.md).

Analyzer selects filter_disassembly.py as start_here: one ready wave-0 PyO3
adapter, readiness 87/priority 66, no keep/blocked/external dependencies.
Risk sites were read. Current binding-free cores/std suffice. Capstone
remains partial (Rust 5.0.6/native 5.0.7); exact finite replay is required.
[Primary-source research](research/filter-disassembly-contracts.md).

Preservation: 7,180 entry files are retained through 7,177 unchanged files
and three exact document before-images. A fresh retained map-pin check
keeps 56 adapters/106,090 cases using ADR-107 mirrors without source-pin
changes. Previous dirty production/Cargo, cases/generated bindings, source/
dependency locks, original C++ and historical verifiers retain bytes. Prior
Rust diffs/gates/tests/builds/benchmarks remain historical ADR-107 evidence.
Only new native characterization, analyzer, map-pin check and preservation
checks ran. [Validation](filter-disassembly-planning/validation.json) |
[Audit](filter-disassembly-planning/AUDIT.md).

Consequences: Await approval of this concrete implementation unit and its
nullable/copy/capacity boundaries before bridge generation, recording or
production changes. No new Rust diff/gate/benchmark/shadow/activation is
claimed. Suspended-vector or same-active-filter aliases, lifecycle/donor
routing, arbitrary registered-callback opcode/LEA/size edits, full graph/
destructor lifetimes, arbitrary opcodes, ARM execution/IR, solver and LLVM
remain separate. Whole-library migration remains incomplete.


## ADR-109: Implement mutable-filter memory disassembly

Status: accepted and implemented (2026-11-25).

Context: The user explicitly approved ADR-108's concrete unit and nullable-
filter, double-copy and fallible-capacity boundaries.

Decision: Owner/scoped disassemble_with_filter(address, Option<&mut F>) passes the
live working vector and actual scoped Context to a stateful filter. Guard
architecture before nullable-filter rejection. Fetch all sixteen captured
bytes, decode, append a clone and advance the independent wrapping cursor,
then invoke filter: true stops, false continues regardless control flow.
Vector edits including zero/full-u32 sizes never change the advanced cursor.
Final block construction copies again without rebasing labels. Both clone
stages follow ADR-029 false Thumb; copied native Thumb is never read.
Top-level working/final-vector reservations use the approved Rust capacity
diagnostic, with no count cap or native exhaustion claim. Errors return no
partial block but retain Context/filter/IT state. Direct filter errors do
not suppress callbacks; errors escaping an ordinary entry leave that kind
sticky, while caught errors allow normal cleanup. Separate nested filtered
calls use the same actual CPU without unsafe or production dependencies.

Evidence: All 3,718 recorded cases match, including all 3,507 frozen inputs. Gate
passes 12/12, four shadow modes have zero mismatches, 20 binding-free tests,
three bridge tests and 24 extra transport traps pass. The unchanged native
matrix rechecks 3,423 complete compositions and ten further repeats (34,230
comparisons), retaining 155,597 ordered rows and 341,871 Python assertions/pass.
Python independently models full vector/cursor/polarity/error/live-state
and suppression rules, including 16/0 outer-fetch callbacks per successful
filter. Captured-byte/address checks additionally cover filter3/routes0-2.
Both native paths share decoder/filter/serializers; general buffers, late
incomplete failures and nested decoder/IT outputs remain regression data.

All 56 retained adapters freshly match 106,090 native/Rust cases. The
measured map has 57 adapters/109,808 cases and unchanged recording pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
938 tests and debug/release builds pass.

Isolated scenario timing is 394.606 us native
versus 285.517 us Rust (1.38x),
including fixture setup, JSON, observations and bridge. No direct API or
application-speed improvement is inferred.
Benchmark verdict: Ship it: every function is faster in Rust, call included.

[Checkpoint](filter-disassembly-unit/CHECKPOINT.md) |
[Validation](filter-disassembly-integration/validation.json) |
[Preservation](filter-disassembly-integration/AUDIT.md) |
[Measured map](filter-disassembly-integration/PORT_MAP.md).

Preservation: The 7,206-file dirty entry boundary retains 7,199 unchanged in-place files
and seven exact before-images. Cargo adds only the verification package;
production stays binding-free with unchanged dependencies. Frozen planning,
prior cases/generated bindings, original C++, source/dependency pins and
historical verifier boundaries retain bytes. No tolerance, waiver or source
activation occurs. An initial recording under the wrong system Python was
rejected and archived as diagnostics; the accepted isolated-Python recording
was sealed before production edits and remains unchanged.

Consequences: Stop at this completed approved unit; no next-unit work has started.
Suspended-vector/same-active-filter aliases, active CPU lifecycle/donor
routing, arbitrary registered-callback opcode/LEA/size edits, full graph/
destructor lifetimes, arbitrary opcodes, ARM execution/IR, solver and LLVM
remain separate. Load rust-anything next; whole-library migration is incomplete.


## ADR-110: Plan NOP execution and common IR lifecycle

Status: native planning complete (2026-11-25); implementation awaits approval.

Context: The user requested the next rust-anything step after ADR-109.
The accepted execution plan starts with NOP/PC once engine dependencies
are present. Native NOP requires real symbolic PC creation/assignment,
physical writes, taint and common IR cleanup; a concrete increment is
insufficient.

Proposal: Take only ARM32/Thumb/AArch64 NOP and native prepared invalid
type 0, with owner process_nop/build_nop_semantics over InstructionHandle.
Preserve distinct entry guards, decoding, force=true LEA before old-effect
clearing, zero-label reads, canonical PC width/odd-bit behavior, real
expression callbacks/ID consumption/attachment, PC untaint and sticky
instruction taint. Postprocessing follows ONLY_ON_SYMBOLIZED priority
over ONLY_ON_TAINTED and runs after native FAULT_UD. Exceptions retain
partial state without unconditional cleanup.

Propose explicit Rust errors for known non-NOP types and handle borrow
conflicts, with exact text/timing in the concrete plan. These are safe
incomplete-migration boundaries, not native fault/alias equivalence.
Retain the existing safe processing buffer guard. Do not expose a general
processing API that silently returns success or FAULT_UD for unported
handlers. HINT, scoped/block/nested execution remain separate.

Evidence: 2,780 complete native direct/decomposed scenarios match, with
ten further repeats (27,800 comparisons), 86,974 complete ordered rows
and 113,372 Python source-derived assertions/pass. Five valid transports
and 91 invalid requests freeze 2,876 future bridge inputs. Shared native
decode/LEA/symbolic/CPU/AST primitives and serializers limit independence;
callback-error partial states and graph/decoder payloads are retained
regression evidence. No final row is masked.

Analyzer start_here is ir_nop.py: one wave-0 ready PyO3 adapter, readiness
87, priority 65, no keep/blocked/external dependencies in this seam.
Read the listed JSON-domain risk sites. Production needs existing cores
and a small EffectSet node-retention helper, with no new external crate.
Capstone remains partial version fit; solver/LLVM remain separate.

[Concrete plan](ir-nop-plan.md) |
[Research](research/ir-nop-contracts.md) |
[Model review](ir-nop-planning/MODEL-REVIEW.md) |
[Validation](ir-nop-planning/validation.json) |
[Audit](ir-nop-planning/AUDIT.md).

Preservation: All 7,325 pre-existing nonignored files retain their bytes
through 7,322 unchanged files and three exact document before-images.
Fresh retained map-pin checks keep 57 adapters/109,808 cases and unchanged
sources. Production/Cargo, old recordings/bindings, original C++ and
historical verifiers remain unchanged. Earlier Rust diff/gate/workspace/
benchmark results remain historical ADR-109 evidence. No new Rust bridge,
recording, diff, gate, benchmark, shadow, source activation, tolerance or
waiver is introduced.

Consequences: Await approval of this one concrete implementation unit
and explicit Rust boundaries before bridging/recording/production edits.
General ISA dispatch, active lifecycle/donor replacement, suspended aliases,
full graph/destructor lifetimes, allocator exhaustion, solver and LLVM
remain separate. Whole-library migration remains incomplete.


## ADR-111: Implement NOP execution and common IR lifecycle

Status: accepted and implemented (2026-11-25).

Context: The user explicitly approved ADR-110's concrete implementation
unit and safe Rust non-NOP, handle-borrow and processing-buffer boundaries.
The original recording was sealed before production implementation.

Decision: Add owner process_nop/build_nop_semantics over InstructionHandle
to the existing binding-free ArmContext, with NopFault values 0/3. Share
the existing decoder stages through short exclusive/shared instruction
edits. Dispatch by the active CPU, accepting ARM32/Thumb NOP type 42,
AArch64 NOP type 458 and explicit invalid type 0. Keep distinct native
unconfigured guards. Known non-NOP types return
`Context::build_nop_semantics(): Instruction type is outside the NOP migration unit.`
after entry validation/processing decode and before common IR mutation.
Fallible handle conflicts return
`Instruction is already borrowed during NOP semantics.`; retain the existing
16-byte processing bound. These are approved incomplete-migration/safe
borrowing boundaries, not native non-NOP or suspended-alias equivalence.

Initialize memory LEAs with force=true before clearing old effects. Publish
each completed operand's address/LEA without copying a whole Instruction or
Context or holding guards across callbacks. Pre-IR clears expressions and
five effect sets, then reads physical PC for a zero address. Preserve other
metadata and sticky taint. NOP uses the real symbolic register factory for
the wrapping canonical-width next PC, retaining callbacks, ID allocation,
owner/physical-write/attachment order and the factory's actual returned
expression tail. Clear PC and returned-expression taint. Retain ARM32's
odd symbolic versus even physical PC and one-way odd-write Thumb switch.

Post-IR ORs expression taint into existing instruction taint. Apply
ONLY_ON_SYMBOLIZED before ONLY_ON_TAINTED; filter each effect's own node
with the small EffectSet::retain_nodes API, preserving groups/identity/
owners. Independently remove concrete expression roots through the registry
and concretize their origins, then collect AST garbage. Type-0 faults still
postprocess; exceptions retain completed state and suppression without
rollback or unconditional later cleanup. Production adds no dependency,
alternate graph, execution engine or unsafe code.

Evidence: All 3,087 recorded cases match, including all 2,876 frozen inputs.
Gate passes 12/12; four shadow modes have zero mismatches, 21 binding-free
tests, three bridge tests and 24 extra transport cases pass. Fresh native
rechecks cover 2,780 complete direct/decomposed scenarios, 27,800 repeat
comparisons, 86,974 complete ordered rows and 113,372 explicit Python
assertions/pass. Both native paths share decode/LEA/symbolic/CPU/AST
primitives and serializers. Callback-error partial states and graph/decoder
payloads remain regression evidence; the frozen MODEL-REVIEW defines
Python's independent bounded checks. No defined row is masked.

All 57 retained adapters freshly match 109,808 native/Rust cases. The
measured map has 58 adapters/112,895 recorded cases with unchanged source
pins. Workspace fmt, locked offline all-target check, warnings-denied
Clippy, 962 tests and debug/release builds pass. Isolated fixture timing
is 255.013 us native versus 119.108 us Rust (2.14x), including setup,
JSON, observations and bridge; no direct API or application-speed claim
follows. Benchmark verdict: Ship it: every function is faster in Rust,
call included. Locked workspace checks validate the root Cargo.lock
despite the unit-local gate warning; gate scans the catching adapter,
with core errors additionally covered by frozen cases and direct tests.

[Checkpoint](ir-nop-unit/CHECKPOINT.md) |
[Validation](ir-nop-integration/validation.json) |
[Preservation](ir-nop-integration/AUDIT.md) |
[Measured map](ir-nop-integration/PORT_MAP.md).

Preservation: The 7,351-file dirty entry boundary retains 7,343 unchanged
in-place files and eight exact before-images. Recordings/generated bindings
were sealed before production edits. Cargo adds only the verification
package, reusing existing dependencies. Frozen planning, original C++,
source/dependency pins, old cases/bindings and historical verifier boundaries
retain bytes. New replay/map helpers rebind historical modules in memory
without rewriting them. No tolerance, known difference, waiver or source
activation occurs.

Consequences: Stop at this completed approved unit; no next-unit work has
started. HINT, general ISA dispatch, scoped/block/nested execution, active
lifecycle/donor replacement, suspended aliases, arbitrary opcodes, full
graph/destructor lifetimes, allocator exhaustion, solver and LLVM remain
separate. Whole-library migration remains incomplete.

## ADR-112: Deliver capabilities and test by impact

Status: accepted workflow (2026-11-25); future capability sequence proposed.

Context: The user reports that increasingly fine migration units are
severely slowing progress. Small steps help locate defects but do not
establish overall reliability. The user requests grouping related APIs
into complete functional units, running affected tests during development,
full regression at integration milestones, and one usable capability per
delivery. ADR-111 is the last implementation checkpoint, with 58 adapters
and 112,895 recorded cases; adapter count is not capability completeness.

Decision: Adopt [delivery-plan.md](delivery-plan.md) as the current delivery
and validation policy. Treat a capability and its callers, overloads,
shared state and required integration as one migration unit. Keep small
implementation/debugging steps inside it, without a new plan, adapter,
crate, approval or full regression for each API. Use the existing plain
production cores and capability-level characterization seams.

Run focused debugging checks followed by affected Rust tests and exact
recorded diffs during development. Include consumers of shared changes,
expanding immediately when impact is uncertain. At a capability integration
milestone, before delivery, require full retained-corpus regression,
workspace checks/builds, relevant integration/shadow checks, refreshed map,
benchmarks and gates for new/changed verification units. An internal
passing step is not a completed capability. Preserve original recordings,
exact behavior and the rule that a delivered port must pass gate.

The next proposed sequence is AArch64 integer data-flow blocks, AArch64
conditional paths, ARM32/Thumb program execution, then remaining native
instruction workloads. The first groups common dispatch/IR, instruction
and BasicBlock processing/prepared semantics, required scoped access and
move/arithmetic/load/store operations around an executable data-flow
scenario. Determine exact instruction forms and tests at its start; this
workflow update does not implement or claim it. Do not split the remaining
NOP scoped/block/HINT/dispatch wrappers into more standalone deliveries.

Consequences: This explicitly supersedes earlier per-API stopping,
separate-planning and repeated full-regression instructions for future
work, including ADR-111's remaining-unit breakdown. Existing scope,
native contracts, compatibility decisions and historical evidence remain
in force. Required reentry/borrowing work belongs with the capability;
new semantic choices still require their own decision. No solver/LLVM,
new platform, tolerance, known difference or source activation is approved.
Detailed future capability scope is proposed, not approved implementation.

Validation: Documentation-only change. No production, dependency,
verification runner, native source or recording changes; no new Rust
test/diff/gate/benchmark result is claimed. ADR-111's results remain
historical. MAP and HANDOFF now point to this policy and distinguish
the next proposed capability from completed work.

## ADR-113: Implement AArch64 integer data-flow blocks

Status: accepted and implemented (2026-11-25).

Context: The user continued with rust-anything after the capability-based
delivery plan and F1 proposal. This authorizes the complete data-flow
capability rather than another NOP wrapper, overload or planning-only unit.

Decision: Add processing/prepared semantics for live instructions and
BasicBlocks, with matching CallbackContext delegates, in the existing
plain Context crate. Implement AArch64 integer MOV/MOVZ/MOVN/MOVK,
ADD/SUB with flags and CMP/CMN/NEG aliases, LDR/STR and NOP through the
existing AST/symbolic/taint/LEA/mode/callback services. Preserve native
pre/post-IR, full-block decode before execution, C/N/V/Z/PC ordering,
memory access before writeback and partial failures. Share expression
factories across exclusive block storage and shared instruction handles,
retaining existing NOP and expression APIs. No whole Instruction/Context
clone or alternate execution engine is introduced.

General entry points explicitly reject unported instruction types instead
of returning fabricated native faults. Malformed prepared integer operands
return a safe Rust error rather than undefined native indexing. Preserve
existing handle-borrow/buffer boundaries. Reuse the existing numeric crate
as a direct Context dependency; add no external production dependency.
One capability-level PyO3 package supplies verification only.

Evidence: 5,206/5,206 new differential cases, gate 12/12 and four shadow
modes with zero mismatches. Native characterization checked 5,168 paired
requests before production edits. All 58 retained adapters freshly match
112,895 cases; the measured map has 59 adapters/118,101 cases with unchanged
recording source pins. Fourteen public binding-free tests and one transport
workload test join the full 977 passing workspace tests. Workspace fmt,
locked offline all-target check, warnings-denied Clippy and debug/release
builds pass. Isolated fixture averages are 713.045 us native versus
181.413 us Rust, 3.93x including setup, observations, JSON and bridge;
this is not an application-speed claim.

[Checkpoint](aarch64-dataflow-unit/CHECKPOINT.md) |
[Validation](aarch64-dataflow-integration/validation.json) |
[Measured map](aarch64-dataflow-integration/PORT_MAP.md).

Oracle boundary: real native Python block processing is observed directly;
prepared-block routes use the source-derived IrBuilder loop over native
single-instruction handlers because Python lacks that overload. The
initial recording remains byte-for-byte identical after extracting caught
callbacks/block-loop helpers and refreshing source-line/fingerprint
metadata to correct the gate's textual raise classification. No expected
case, mismatch, tolerance, known difference or historical verifier receipt
was changed. Source research and explicit public failure tests complement
the finite recording; complete graph/destructor lifetimes are not claimed.

Consequences: F1 is complete as one usable capability. F2, AArch64
conditional paths, is next proposed and unclaimed. Other ARM32/Thumb
execution, SIMD and remaining handlers, suspended aliases/active lifecycle,
solver/LLVM and additional targets remain open. Continue the affected-test
development/full-regression milestone cadence in ADR-112.

## ADR-114: Implement AArch64 conditional execution paths

Status: accepted and implemented (2026-11-25).

Context: The user continued with rust-anything after ADR-113 completed F1
and proposed F2. This authorizes the next complete program capability
under ADR-112, including its related handlers, scoped integration and
acceptance workloads.

Decision: Extend existing Context/scoped Instruction/BasicBlock processing
and prepared semantics with B/B.cond, BL/BLR/BR/RET, CBZ/CBNZ, TBZ/TBNZ
and TST, reusing the existing AST, expression, path, taint, callback and
IR services. Preserve native PC/LR publication and taint order, conditional
flag reads, expression-root versus condition-taken behavior, path modes,
thread IDs, both equal-destination path records and partial failures.
RET creates no path or taken flag; unconditional B leaves taken unchanged;
false conditional outcomes never clear a pre-existing true flag. Expose
scoped register-taint mutation through the actual owner for callback use.

Existing borrowing, buffer, malformed-operand and migration-domain errors
remain explicit. Production dependencies do not change and no unsafe code
is added. One verification package covers the capability. Update the old
public migration-gap test to use still-unported EOR now that B is supported;
preserve all its assertions and the exact original test before-image.

Evidence: All 6,811 new cases match, including 6,600 valid native requests;
the sealed corrected recording repeats exactly before production changes.
Gate passes 12/12 and four shadow modes have zero mismatches. All 59
retained adapters freshly match 118,101 native/Rust cases; affected F1/NOP
gates both pass 12/12 in isolated copies. The measured map has 60 adapters
and 124,912 cases with unchanged recording source pins. Thirteen new
public capability tests and one transport test join 991 passing workspace
tests; fmt, locked offline all-target check, warnings-denied Clippy and
debug/release builds pass. Isolated fixture averages are 684.274 us native
versus 153.525 us Rust, 4.46x including setup, JSON, observations, traversal
and bridge; no application-speed claim follows.

[Checkpoint](aarch64-controlflow-unit/CHECKPOINT.md) |
[Validation](aarch64-controlflow-integration/validation.json) |
[Measured map](aarch64-controlflow-integration/PORT_MAP.md).

Oracle/preservation: Prepared block routes retain the source-derived
IrBuilder loop around real native single-instruction handlers because
Python lacks that overload. A failed preflight used a setter absent from
the native binding; it is retained separately and excluded from final
counts. Corrected final cases/adapter/generated bindings were sealed
before production edits and retain bytes; native repeated execution also
checks sticky taken state. Historical artifacts retain bytes or explicit
before-images. The gate scans the catching verification seam; recorded
partial state and direct Rust tests additionally cover core errors.
No expected result, tolerance, known difference or source activation changed.

Consequences: F1 and F2 are complete as two usable execution capabilities.
F3, ARM32/Thumb program execution, is next proposed/unclaimed. Remaining
native handlers, pointer authentication, conditional selects/comparisons,
suspended aliases/active lifecycle, solver/LLVM and new targets stay open.
Finite corpora do not establish full ISA or graph/destructor equivalence.

## ADR-115: Implement coherent ARM32/Thumb program execution

Status: accepted and implemented (2026-11-25).

Context: The user continued with rust-anything after F2 proposed F3.
ADR-112 treats its related handlers, entry points and acceptance workloads
as one capability; routine internal steps need no separate checkpoint.

Decision: Extend the existing binding-free owner/scoped execution APIs
with ARM32/Thumb MOV/MOVW/MOVT, ADD/ADDW, SUB/SUBW, CMP/CMN, word LDR/STR,
B/BL/BLX/BX, CBZ/CBNZ, IT and decoded LSL/LSR forms. Reuse the existing
decoder, AST, symbolic factories, taint, paths and common IR. Preserve
native conditional old-value reads/ITEs, flag updates, raw-PC BL links,
delayed mode exchange and CBNZ's inverted taken flag. Prepared malformed
metadata and callback-shrunk operands return safe errors. Add no production
dependency or unsafe code.

All 13,663 new cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All 60 retained adapters freshly match
124,912 cases. Affected F1/F2/NOP/ARM32 gates pass 12/12;
the measured map has 61 adapters/138,575 cases with unchanged recording
source pins. Fourteen public capability tests, two shift tests and one
transport test join 1,008 passing workspace tests; fmt/check/Clippy and
debug/release builds pass. Isolated fixture averages are 386.761 us
native versus 260.136 us Rust, 1.49x including setup, observations,
JSON, traversal and bridge. This is not an application-speed claim.

[Checkpoint](arm32-execution-unit/CHECKPOINT.md) |
[Validation](arm32-execution-integration/validation.json) |
[Measured map](arm32-execution-integration/PORT_MAP.md).

Oracle boundary: prepared blocks use the source-derived IrBuilder loop
around real native handlers. ADR-029's existing equivalent-key membership
rule stabilizes pointer-tied effect observations, retaining every node and
value; the initial preflight remains separately preserved. Final recordings
repeat exactly and are sealed before dispatch wiring. Historical artifacts
retain bytes or exact approved before-images. No expected mismatch,
tolerance, known difference or source activation changes.

Consequences: F1-F3 are complete. F4, remaining ARM execution coverage,
is next proposed/unclaimed. Other shifts and native handlers, SIMD,
byte/halfword/multi-register/exclusive memory, suspended aliases/active
lifecycle, solver/LLVM and new targets remain open. Finite recordings and
tests do not establish full ISA or graph/destructor equivalence.

## ADR-116: Deliver AArch64 bit manipulation programs

Status: accepted and implemented (2026-11-25).

Context: The user continued rust-anything after F3 proposed remaining ARM
coverage. ADR-112 groups related handlers and their caller workloads into
usable capabilities. F4a is the first coherent family within F4, not a
claim that all remaining ARM semantics are complete.

Decision: The binding-free owner/scoped Instruction/BasicBlock processing and prepared
semantics APIs now execute scalar W/X AND/ANDS, BIC/BICS, EOR/EON, ORR/ORN,
MVN, ASR/LSL/LSR/ROR, EXTR, CLS/CLZ, RBIT, REV/REV16/REV32. Complete public
programs load, mix, rotate, mask and store symbolic/tainted data, branch on
logical flags and permute bytes. Both immediate and variable decoded shifts
are supported. REV32 is scalar X only; SIMD/REV64 and general bitfields
remain outside this capability. No new public entry point is required.

Logical flags use the actual returned destination expression and native
C/N/V/Z publication order. EXTR's offset is metadata without an immediate
read effect. ROR preserves the existing symbolic-index rotation mode, and
CLZ/CLS retain the native nested ASTs. Source/destination taint is queried
after publication callbacks; callback failures preserve completed stages.
Existing safe borrow, malformed prepared operand and migration-domain
errors remain explicit. No production dependency or unsafe code is added.

All 22,411 new cases match; gate passes 12/12 and all four shadow
modes have zero mismatches. All 61 retained adapters freshly match
138,575 native/Rust cases; affected F1/F2/F3/NOP gates pass 12/12.
The measured map has 62 adapters/160,986 cases with unchanged recording
source pins. Thirteen public capability tests and one transport test join
1,022 passing workspace tests. Fmt, locked offline all-target check,
warnings-denied Clippy and debug/release builds pass. Isolated fixtures average
735.881 us native versus 201.196 us Rust,
3.66x including setup, observations, JSON, traversal and bridge.
This measures the characterization fixture, not application speed.

[Checkpoint](aarch64-bitops-unit/CHECKPOINT.md) |
[Validation](aarch64-bitops-integration/validation.json).

The checkpoint states exact native/shared oracle boundaries, finite input
coverage and preservation receipts. No behavior difference, float tolerance,
expected-result edit or source activation was introduced.

Consequences: F1-F3 and F4a are delivered. F4's other ARM instruction families remain
open, including ARM32 logical/other shifts, arithmetic/multiply/divide,
general bitfields, conditional selects, additional memory handlers and SIMD.
Solver/LLVM, active lifecycle/suspended aliases and new targets remain open.
Whole-library migration is incomplete. Continue with one coherent workload
capability under ADR-112 and load rust-anything.

## ADR-117: Deliver AArch64 arithmetic programs

Status: accepted and implemented (2026-11-25).

Context: The user continued rust-anything after F4a. ADR-112 groups related
native handlers and their callers into one usable capability; F4b is the
arithmetic family within the already accepted ARM execution scope.

Decision: The binding-free owner/scoped Instruction/BasicBlock processing and prepared
semantics APIs now execute scalar W/X ADC/ADCS, SBC/SBCS, NGC/NGCS,
MUL/MNEG, MADD/MSUB, SDIV/UDIV; SMADDL/SMSUBL/SMULL/SMNEGL and
UMADDL/UMSUBL/UMULL/UMNEGL; SMULH/UMULH. Public programs load,
multiply/accumulate/divide and store symbolic/tainted values, propagate
carries/borrows and branch on arithmetic flags. No new public API is required.

Carry inputs retain their register-read effects. Flags use the actual returned
destination expression and native C/N/V/Z order; SBC retains source-1 range
metadata. Division preserves the zero-divisor ITE and wrapping signed overflow.
Long/high multiplication retains signed/unsigned extension and accumulator-left
AST shapes. All source operands are read before constructing the operation;
taint is queried after publication callbacks. Partial errors preserve completed
state. Existing malformed operand, safe borrow and migration-domain errors
remain explicit. No unsafe or production dependency is added.

All 15,091 new cases match; gate passes 12/12.
All four shadow modes have zero mismatches. All 62 retained
adapters freshly match 160,986 native/Rust cases; affected
F1/F2/F3/F4a/NOP gates pass. The measured map has 63
adapters/176,077 cases with unchanged recording source pins.
Thirteen public capability tests and one transport test join
1,036 passing workspace tests.
Fmt, locked offline all-target check, warnings-denied Clippy and debug/release
builds pass. Isolated fixtures average 853.967 us native
versus 225.614 us Rust, 3.79x including setup,
observations, JSON, traversal and bridge. This measures the characterization
fixture, not application speed.

[Checkpoint](aarch64-arithmetic-unit/CHECKPOINT.md) |
[Validation](aarch64-arithmetic-integration/validation.json).
The checkpoint states exact oracle, finite coverage and preservation boundaries.
No behavior difference, tolerance, gate waiver or source activation is introduced.

Consequences: F1-F3, F4a and F4b are delivered. Remaining F4 families include ARM32
logical/other shifts and additional arithmetic, general bitfields, conditional
selects, other memory handlers and SIMD. Solver/LLVM, active lifecycle/suspended
aliases and new targets remain open. Whole-library migration is incomplete.
Continue with one coherent workload capability under ADR-112 and rust-anything.

## ADR-118: Deliver AArch64 conditional selection programs

Status: accepted and implemented (2026-11-25).

Context: The user continued rust-anything after F4b. ADR-112 groups related
native handlers and their callers into one usable capability; F4c delivers
conditional selection within the accepted ARM execution scope.

Decision: The binding-free owner/scoped Instruction/BasicBlock processing and prepared
semantics APIs now execute scalar W/X CSEL, CSINC, CSINV, CSNEG and decoded
CINC, CINV, CNEG, CSET, CSETM aliases. Public programs compare symbolic/tainted
values, select signed maxima and unsigned minima without branches, construct
condition masks and store results. No new public API is required.

All native conditions reuse the exact predicates and flag-read order. Sources
are read before flags, with two separate reads for CNEG. CINC/CSET/CSETM use
flag-only taint; CINV/CNEG retain existing destination taint; the four base
handlers combine both sources and ignore flag taint. These queries occur
after publication callbacks. Selection preserves conditionTaken and NZCV and
adds no path constraint. AL/default selects the first expression without flag
reads or an ITE. Partial failures retain completed stages. Existing malformed
operand, safe borrow and migration-domain errors remain explicit. No unsafe
or production dependency is added.

All 22,099 new cases match; gate passes 12/12.
All four shadow modes have zero mismatches. All 63 retained
adapters freshly match 176,077 native/Rust cases; affected
F1/F2/F3/F4a/F4b/NOP gates pass. The measured map has 64
adapters/198,176 cases with unchanged recording source pins.
Twelve public capability tests and one transport test join
1,049 passing workspace tests.
Fmt, locked offline all-target check, warnings-denied Clippy and debug/release
builds pass. Isolated fixtures average 783.521 us native
versus 155.503 us Rust, 5.04x including setup,
observations, JSON, traversal and bridge. This measures the characterization
fixture, not application speed.

[Checkpoint](aarch64-select-unit/CHECKPOINT.md) |
[Validation](aarch64-select-integration/validation.json).
The checkpoint states the exact oracle, finite coverage and preservation
boundaries. No behavior difference, tolerance or source activation is introduced.

Consequences: F1-F3 and F4a-F4c are delivered. Remaining F4 families include ARM32
logical/other shifts and additional arithmetic, general bitfields, conditional
comparisons, other memory handlers and SIMD. Solver/LLVM, active lifecycle/
suspended aliases and new targets remain open. Whole-library migration is
incomplete. Continue with one coherent workload capability under ADR-112
and rust-anything.

## ADR-119: Deliver AArch64 conditional comparison programs

Status: accepted and implemented (2026-11-25).

Context: The user continued rust-anything after F4c. ADR-112 groups related
handlers and their callers into one usable capability in the accepted ARM scope.

Decision: Existing binding-free owner/scoped Instruction/BasicBlock processing and
prepared-semantics APIs now execute scalar W/X CCMP and CCMN, register and
five-bit immediate forms. Public programs chain comparisons, select values,
follow conditional paths and store results with symbolic/tainted inputs.

Preserve the native temporary expression before condition reads, a single
incoming-condition snapshot, nested flag ITEs and C/N/V/Z then PC publication.
Flags inherit temporary source taint even when fallback constants are selected;
condition-only taint is ignored. Comparison creates no path or conditionTaken
change. Actual returned expression roots, callback mutation/reentry and partial
errors retain their completed effects. Existing malformed operand, safe borrow
and migration-domain errors remain explicit. No unsafe or production dependency
is added.

All 21,139 new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All 64 retained
adapters freshly match 198,176 native/Rust cases; affected
F1/F2/F3/F4a/F4b/F4c/NOP gates pass. The measured map has
65 adapters/219,315 cases with unchanged recording source pins.
Twelve new public capability tests and one transport test join
1,062 passing workspace tests.
Workspace fmt, locked offline all-target check, warnings-denied Clippy and
debug/release builds pass. Isolated characterization fixtures average
947.257 us native versus 334.643 us Rust,
2.83x including setup, observations, JSON, traversal and bridge.
This measures the fixture, not application speed.

[Checkpoint](aarch64-comparison-unit/CHECKPOINT.md) |
[Validation](aarch64-comparison-integration/validation.json).
The checkpoint states exact oracle, finite coverage and preservation boundaries.
No behavior difference, tolerance, waiver or source activation is introduced.

Consequences: F1-F3 and F4a-F4d are delivered. Remaining F4 families include ARM32
logical/other shifts and additional arithmetic, general bitfields, other memory
handlers and SIMD. Solver/LLVM, active lifecycle/suspended aliases and new
targets remain open. Whole-library migration is incomplete. Continue with one
coherent workload capability under ADR-112 and rust-anything.

## ADR-120: Deliver ARM32/Thumb integer programs

Status: accepted and implemented (2026-11-25).

Context: The user continued rust-anything after F4d and explicitly requested
larger migration units. This capability groups 25 related scalar handlers,
their shared flags/conditional state and caller workloads in one delivery.

Decision: Existing binding-free owner/scoped Instruction/BasicBlock processing and
prepared-semantics APIs now execute ARM32/Thumb scalar AND/BIC/EOR/ORR/ORN/MVN,
TST/TEQ, ASR/ROR/RRX/CLZ, ADC/SBC/RSB/RSC, MUL/MLA/MLS,
SMULL/UMULL/SMLAL/UMLAL and SDIV/UDIV. Existing LSL/LSR and ADD/SUB remain
integrated. Public ARM and Thumb programs load symbolic/tainted values,
mix/shift, multiply/divide and store results without Python.

Preserve native conditional ITEs, flag order, callback staging and completed
partial effects. MLA/MLS omit accumulator taint; long products publish low
then high before spreading taint. Native raw-PC readers, ORN's condition
snapshot, RRX carry-taint rule, zero-divisor ITEs, 96-bit multiplication trees
and expression comments remain exact. Existing safe-borrow, malformed-operand
and migration-domain diagnostics remain explicit. No production dependency
or unsafe code is added. No new public entry point is needed.

All 17,159 new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All 65 retained
adapters freshly match 219,315 native/Rust cases; all eight affected
F1/F2/F3/F4a-d/NOP gates pass. The measured map has
66 adapters/236,474 cases with unchanged recording source pins.
Eight new public workload tests, seven logical/shift tests and one transport
test join 1,078 passing workspace tests.
Workspace fmt, locked offline all-target check, warnings-denied Clippy and
debug/release builds pass. Isolated characterization fixtures average
359.994 us native versus 228.240 us Rust,
1.58x including setup, observations, JSON, traversal and bridge.
This measures the fixture, not application speed.

[Checkpoint](arm32-integer-unit/CHECKPOINT.md) |
[Validation](arm32-integer-integration/validation.json).
The checkpoint states exact oracle, finite coverage and preservation boundaries.

Consequences: F1-F3 and F4a-F4e are delivered. General bitfields, further ARM32 scalar/DSP
handlers, remaining memory handlers and SIMD remain open. Solver/LLVM,
active lifecycle/suspended aliases and new targets remain open.
Whole-library migration is incomplete. Continue with one coherent workload
capability under ADR-112 and rust-anything, keeping related handlers together.

## ADR-121: Deliver ARM field parsing and packing programs

Status: accepted and implemented (2026-11-25).

Context: The user continued rust-anything and requested larger migration units.
This single capability groups 31 related AArch64/ARM32 handlers, shared engines
and public parsing/packing workloads. Internal handlers are not separate deliveries.

Decision: Existing binding-free owner/scoped Instruction/BasicBlock processing and
prepared-semantics APIs now execute 31 additional native scalar handlers:
AArch64 BFI/BFXIL/SBFIZ/SBFX/UBFIZ/UBFX, SXTB/SXTH/SXTW/UXTB/UXTH;
ARM32 BFC/BFI/SBFX/UBFX, SXTB/SXTH/SXTB16/SXTAB/SXTAH/SXTAB16 and unsigned
counterparts, RBIT/REV/REV16/REVSH. ARM and Thumb recorded forms parse,
repack and store fields; public Rust workloads also load symbolic/tainted inputs.

Preserve native extract/concat/extension ASTs, metadata-only field immediates,
read/publication/PC ordering and callback replacement/partial failures.
AArch64 insertion unions destination taint; ARM32 BFI ignores retained destination
taint and BFC uses immediate taint. Paired adds wrap independently per halfword.
RBIT/REV16 snapshot the second condition before publication, and REV keeps its
special pipelined-PC and execution-mode behavior. Existing malformed-operand,
safe-borrow and migration-domain diagnostics remain explicit. No unsafe or
production dependency is added; no new public entry point is required.

All 14,879 new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All 66 retained
adapters freshly match 236,474 native/Rust cases; all nine affected
execution/NOP gates pass. The measured map has 67 adapters and
251,353 cases with unchanged recording source pins.
Nineteen public field workload/model tests and one transport test join
1,098 passing workspace tests. Workspace fmt,
locked offline all-target check, warnings-denied Clippy and debug/release builds pass.
Independent concrete native models pass 2,534 checks.
Characterization fixture timing is 557.100 us native versus
176.306 us Rust, 3.16x including setup, observations,
JSON, traversal and bridge. This measures the fixture, not application speed.

[Checkpoint](arm-field-unit/CHECKPOINT.md) states exact oracle, finite decoded-form
and preservation boundaries. Historical compiled Cargo caches are reproducible
outputs, excluded from entry-byte preservation; sources/recordings/receipts retain
exact bytes or before-images. Existing UXTB rejection regression uses YIELD now.

Consequences: F1-F3 and F4a-F4f are delivered. Remaining memory handlers, further scalar/DSP
families and SIMD remain open, along with solver/LLVM, active lifecycle aliases
and new release targets. Whole-library migration is incomplete. Continue with
one coherent workload capability under ADR-112 and rust-anything.

## ADR-122: Prioritize AArch64 and deliver its memory programs

Status: accepted and implemented (2026-11-25).

Context: The user continued rust-anything, requested capability-sized units
and explicitly prioritized full AArch64 migration before further 32-bit work.

Decision: Follow that architecture order. AArch64 W-register forms belong to
the 64-bit architecture and remain included. Deliver related handlers and
callers together under ADR-112.

Existing binding-free owner/scoped Instruction/BasicBlock processing and
prepared-semantics APIs now execute 62 additional AArch64 memory handlers.
Together with the existing LDR/STR, all 64 native non-structure memory handlers
are covered: byte/halfword/signed loads, unscaled/unprivileged/acquire/release,
register pairs and exclusive load/store sequences. Single and pair transfers
include the decoded B/H/S/D/Q forms of LDR/STR, LDUR/STUR and LDNP/LDP/STNP/STP.
Public programs parse signed packets, transform/copy pairs with writeback,
copy symbolic Q-register pairs and run exclusive increment/retry sequences.

Native literal LDRSW keeps its eight-byte access and discarded-byte taint;
pair loads publish both destinations before applying whole-access taint.
Exclusive stores snapshot the existing byte monitor before source callbacks,
read sources on failure, publish status before optional memory, and clear only
the requested range before PC. Partial failures retain completed effects and
monitor state. Shared writeback preserves live base/LEA/callback staging.
CallbackContext now forwards set_memory_taint to the actual owner. CPU monitor
storage is reused; no new production dependency or unsafe code is added.
ARM32 production execution is unchanged.

All 10,561 new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All 67 retained
adapters freshly match 251,353 native/Rust cases; all 10 affected
execution/NOP gates pass. The measured map has 68 adapters and
261,914 cases with unchanged recording source pins.
Sixteen public memory/monitor tests and one transport test join
1,115 passing workspace tests. Workspace fmt,
locked offline all-target check, warnings-denied Clippy and debug/release builds pass.
Independent native models pass 2,904 checks;
the public width test additionally checks 114 independent Rust results.
Characterization fixture timing is 1036.992 us native versus
375.055 us Rust, 2.76x including setup, observations,
JSON, traversal and bridge. This measures the fixture, not application speed.

[Checkpoint](aarch64-memory-unit/CHECKPOINT.md) |
[Validation](aarch64-memory-integration/validation.json).
The checkpoint states the finite coverage and preservation boundaries.
No behavior difference, tolerance or activation is introduced.

Consequences: F1-F3 and F4a-F4g are delivered. The current priority is completion of
AArch64 before further ARM32/Thumb porting, using capability-sized units.
Remaining AArch64 groups include ADR/ADRP, system/barrier/fault behavior,
authentication/control forms and SIMD (including LD3/LD4 structure loads and
vector forms of shared handlers). Source and oracle/decoder support must be
inventoried before claiming each group. LDAXP/STLXP have enum values but no
native dispatch. Solver/LLVM, active lifecycle aliases and new release targets
retain their existing scope decisions. Whole-library migration is incomplete.

## ADR-123: Deliver AArch64 system and authenticated control programs

Status: accepted and implemented (2026-11-25).

Context: The user continued rust-anything and reiterated capability-sized units.
ADR-112 and ADR-122 retain AArch64-first scope.

Decision: Existing binding-free owner/scoped instruction and block processing and prepared
semantics now execute all 21 native address/system/authentication handlers:
ADR/ADRP, MRS/MSR, DMB/DSB/ISB, BRK/SVC, PACIA/PACIB/PACIZA/PACIZB and eight
authenticated branch/call forms. Public programs access position-independent
data, transfer symbolic/tainted system registers, cross barriers, stop at a
breakpoint and run authenticated calls through RET to SVC.

The port preserves native resolved-address ASTs with live PC taint, independent
64-bit NZCV, PAC pointer passthrough and ignored branch modifiers. BRK publishes
PC before returning Breakpoint; SVC returns NoFault. The owner fault latch is
reset after pre-IR and can be replaced by callback reentry. Existing BR/BLR
publication, taint and path ordering is reused. No production crate, dependency
or unsafe code is added; ARM32 execution handlers are unchanged.

All 5,395 new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All 68 retained adapters
freshly match 261,914 native/Rust cases; all 11 affected execution/NOP
gates pass. The measured map has 69 adapters and
267,309 cases with unchanged recording source pins.
Fourteen public system/control tests and one transport test join
1,130 passing workspace tests. Workspace fmt, locked offline
all-target check, warnings-denied Clippy and debug/release builds pass.
Independent native word/integer/byte models pass 1,728 checks.
Characterization fixture timing is 797.523 us native versus
225.217 us Rust, 3.54x including setup, observations,
JSON, traversal and bridge. This measures the fixture, not application speed.

The corpus covers 108 input-only programs, 5,184 structured requests and 211
generated invalid requests; six public routes, eight mode combinations and
eleven callback configurations. All eight calibrated authenticated callers
execute the target block and RET across all six routes. Thirteen representative
system-register names include independent NZCV, TLS, counter and control state.
This does not claim every system-register encoding, arbitrary prepared operand
mutation, PAC cryptography, hardware privilege or concurrent barrier ordering.

The initial 4,771 cases were sealed before dispatch wiring. A native-only
supplement adds 624 cases with exact architectural ADR encodings after discovering
Keystone's displacement convention. Every initial input program, request and
expected result retains its bytes; the corpus remains an exact prefix. Both
seals and the supplemental receipt are retained and checked. Prepared block
routes compose the native per-instruction APIs. ADR-029 effect membership is
retained. No behavior difference, tolerance, source activation or gate waiver.

Consequences: F1-F3 and F4a-F4h are delivered. AArch64 remains the priority before further
ARM32/Thumb work. Remaining native AArch64 scope is SIMD, including LD3/LD4
structure loads, MOVI/FMOV/UMOV/XTN and vector forms of shared handlers.
Inventory decoder/oracle forms before claiming that capability. Native-unsupported
PAC/AUT aliases, PSTATE forms and LDAXP/STLXP remain explicit source/decoder
limits. Solver/LLVM, lifecycle aliases and new release targets retain their
existing decisions. Whole-library migration is incomplete.

## ADR-124: Deliver native AArch64 SIMD programs

Status: accepted and implemented (2026-11-25).

Context: The user authorized the next rust-anything unit after F4h; ADR-112 and ADR-122 retain capability-sized, AArch64-first scope.

Decision: Existing binding-free owner/scoped instruction and BasicBlock processing and
prepared-semantics APIs now execute the eight remaining dedicated native SIMD
handlers: FMOV, LD3/LD3R/LD4/LD4R, MOVI, UMOV and XTN. Shared MOV, ADD/SUB,
MUL/SMULL/UMULL/NEG, logical and bit-transform handlers accept the recorded
vector forms and scalar D forms. Public workloads deinterleave data, transform
and store a symbolic vector, replicate/narrow packed data and extract scalars.

Native packed arithmetic, fixed-32-bit multiply extension, source lane width
errors, AND/EOR/ORR short-arrangement truncation, dropped MSL decoration,
unlinked UMOV reads, nested XTN concat shape, repeated replicate reads,
expression-only structure-load taint and live post-index base reads are preserved.
No production crate, dependency, unsafe code or public entry point is added.

All 11,491 new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All 69 retained native
corpora freshly match 267,309 cases; the final rebuilt Rust replay matches
all 278,800 cases across 70 adapters, bound to final source and DLL hashes.
All 12 affected execution/NOP gates pass. The measured map has
70 adapters and 278,800 cases with unchanged source pins.
Sixteen public SIMD tests and one transport test join 1,147 passing
workspace tests. Fmt, locked offline all-target check, warnings-denied Clippy and
debug/release builds pass. Independent native models pass
3,306 byte/integer/IEEE checks.
Characterization fixtures average 1111.248 us native versus
515.814 us Rust, 2.15x including setup, observations,
JSON, traversal and bridge. This measures the fixtures, not application speed.

The corpus covers 201 immutable input programs, 11,280 structured requests and
211 generated invalid requests; six public routes, eight mode combinations and
fifteen hook configurations. Three complete caller programs finish across all
six routes. 180 programs have successful native executions; 21 intentionally
reach native errors. Static dispatch coverage is separate from this finite
behavioral evidence and does not claim a hardware NEON implementation.

The original 9,883 cases remain an exact byte prefix. A first native-only
supplement adds 768 actual parent-Q-register publication failure/live-base cases;
a second adds 840 widening/scalar-D/multiply-lane cases before widening routes
are wired. Every earlier program and expected observation retains its bytes or
an exact frozen copy. Sources, recordings, bindings and receipts retain entry
bytes or before-images; reproducible Cargo caches are excluded. No tolerance,
known difference, source activation or historical gate waiver is introduced.

Consequences: F1-F3 and F4a-F4i are delivered. Static source inventory finds Rust routes for
all 175 instruction IDs in the pinned native AArch64 dispatch. This is handler
routing coverage, not all-encoding or arbitrary prepared-operand conformance.
The recorded forms and explicit native errors remain the supported boundary.
Native-unsupported SIMD families (including LD1/LD2, DUP, XTN2 and floating
arithmetic), PAC/AUT aliases, PSTATE and LDAXP/STLXP remain source/decoder limits.
Remaining ARM32/Thumb families can be inventoried for the next capability;
solver/LLVM, lifecycle aliases and new release targets retain existing decisions.
Whole-library migration is incomplete. No capability is currently claimed.

## ADR-125: Deliver ARM32/Thumb packet memory and exclusive updates

Status: accepted and implemented (2026-11-25).

Context: The user authorized the next rust-anything unit and ARM/Thumb after native AArch64 completion. ADR-112's capability workflow applies.

Decision: The existing binding-free owner/scoped Instruction and BasicBlock processing
and prepared-semantics APIs execute ten additional native handlers:
LDRB/LDRH/LDRSB/LDRSH, STRB/STRH, LDRD/STRD and LDREX/STREX. ARM and Thumb
programs decode signed packet fields, copy two symbolic words, and perform
successful/failed/repeated exclusive word updates with native-equivalent taint,
condition/IT state, live-base writeback, callbacks and partial failures.

The port preserves signed-load pre-index comments, fixed-address pair reads,
LDRD's old-first-register second state update, unconditional tag updates,
failed STREX memory publication/taint and separately observed status/tag order.
No production crate, dependency, unsafe code or new public entry point is added.

All 9,051 new recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All 70 retained native/Rust
corpora freshly match 278,800 cases; the final rebuilt Rust replay
matches 287,851 cases across 71 adapters, bound to final source
and DLL hashes. All 13 retained execution/NOP gates pass.
Workspace fmt, locked offline all-target check, warnings-denied Clippy, all
1,160 tests and debug/release builds pass.
Twelve new public Rust tests and one transport test are included; the width
test independently checks 2,048 signed/unsigned results. Native-only byte and
integer models pass 1,392 checks.
The bridge-inclusive fixture benchmark measures 496.688 us native
versus 394.521 us Rust (1.26x). These numbers include setup,
JSON, AST observation and transport; they do not establish application speed.

The corpus contains 146 immutable input program entries, 8,840 structured requests and
211 generated invalid inputs. Six caller programs finish across all six public
routes; eight mode combinations and thirteen hook configurations are observed.
Every original recording, binding and historical receipt retains its entry
bytes or a shared-file before-image. No tolerance, known difference, source
activation or gate waiver is introduced. The initial 8,331 cases remain an exact
prefix; native-only STRH register post-index supplements add 720 cases. A recovered
setup attempt left three duplicate input aliases; their valid recordings and
the original aliases are all retained with procedural receipts, without rewriting
any expected output. Hardware atomicity, other exclusive
sizes and arbitrary prepared-operand mutations are outside this finite contract.

Consequences: AArch64 retains routes for all 175 native-dispatched IDs (ADR-124's finite
form limits still apply). ARM32 now routes 77 of 92 native-dispatched IDs.
F4j is complete; the 15 open ARM32 IDs are ADR, LDM/STM/STMIB/PUSH/POP,
TBB/TBH, PKHBT/PKHTB, SMLABB/SMLABT/SMLATB/SMLATT and UMAAL. Inventory a
coherent stack/multi-register or packed-integer capability next. Whole-library
migration remains incomplete; no capability is currently claimed. Solver/LLVM,
lifecycle aliases and release-target decisions retain their existing boundaries.

## ADR-126: Deliver remaining native ARM32 stack, table dispatch and DSP programs

Status: accepted and implemented (2026-11-25).

Context: The user requested continued rust-anything migration without overly fine units. ADR-112 applies.

Decision: The existing binding-free owner/scoped Instruction and BasicBlock processing
and prepared-semantics APIs execute the fifteen remaining native ARM32 handlers:
ADR, LDM/STM/STMIB/PUSH/POP, TBB/TBH, PKHBT/PKHTB,
SMLABB/SMLABT/SMLATB/SMLATT and UMAAL. ARM/Thumb caller programs save/restore
symbolic registers, compute signed packed products, copy register sets, return
through a loaded PC and execute byte/halfword table-selected target blocks.

Preserve native false-PUSH address stores, live stack/base observations,
multi-load PC/interworking behavior, packed AST widths, accumulator-taint
omissions and UMAAL's two separate destination addends. Reuse the shared paired
multiply path and existing engines. Add one verification adapter; no production
crate/dependency, unsafe code or public entry point is added.

All 5,883 recorded cases match; gate passes 12/12.
Four shadow modes have zero mismatches. All 71 retained native/Rust
corpora freshly match 287,851 cases; final rebuilt Rust replay matches
293,734 cases across 72 adapters, bound to final source
and DLL hashes. All 14 retained execution/NOP gates pass.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
1,173 tests and debug/release builds pass.
Twelve new public Rust tests and one transport test are included. Public integer
models check 512 signed products, 64 UMAAL word results and 64 packed results;
native-only integer/byte models pass 2,412 checks.
The bridge-inclusive fixture benchmark measures 614.396 us native
versus 479.725 us Rust (1.28x), including setup,
JSON, AST observations and transport. This does not establish application speed.

The corpus covers 96 input programs, 5,672 structured requests and 211 generated
invalid requests, six public routes, eight mode combinations and thirteen hook
configurations. Ten complete callers finish on all six routes. The initial
5,019 cases and 84 programs remain unchanged; a native-only supplement appends
864 cases and twelve complete-return/table/IT/overlap/unaligned-PC programs.

Native-only probes identify access violations for optimized overlapping SMLA
forms when an AST collapses to a reference without children. Those combinations
are outside this finite corpus; overlapping forms in other modes and optimized
nonoverlapping forms remain covered. Rust reports malformed operands safely;
no native-crash equivalence or all-encoding/hardware conformance is claimed.
The initial failed DLL-runtime recording is retained separately as a failed
setup artifact. Initial native ground truth was repeated and sealed before
production wiring, with the supplemental corpus recorded separately.

All historical sources, recordings, bindings and receipts retain entry bytes
or exact shared-file before-images; reproducible Cargo caches are excluded.
No tolerance, known difference, source activation or historical gate waiver.

Consequences: AArch64 has Rust routes for all 175 native-dispatched instruction IDs and
ARM32/Thumb for all 92, subject to the finite recorded-form boundaries and
explicit native source/decoder limits. This completes native ARM instruction
handler routing, not the whole library. Solver/LLVM integration, lifecycle
aliases and release-target decisions retain their existing boundaries.
No capability is currently claimed; continue with one coherent capability
under ADR-112 after the next user continuation.

## ADR-127: Deliver complete symbolic program Python/SMT export

Status: accepted and implemented (2026-11-25).

Context: The user requested continued rust-anything migration without overly
fine units. Native ARM instruction routing is complete under ADR-126, while
complete symbolic-expression export remains absent from the Rust front-facing
API. Python/SMT text generation is solver-free and uses the accepted graph,
expression registry and representation machinery.

Decision: Deliver one capability comprising complete sorted SSA slices,
transitive variables, Python arrays and helper definitions, expression comments,
instruction disassembly and SMT direct-conjunct assertion output. Expose it
through the existing binding-free AST, ArmContext and CallbackContext APIs;
include ARM32, Thumb and AArch64 execution callers and a runnable public example.
Reuse current graph/render/search/slice functions and add one verification
package, with no new production crate, registry dependency or unsafe code.

Preserve native representation changes before errors, success-only restoration,
duplicate conjuncts, forward-ID behavior, raw string output, expression comments
when disassembly is disabled, and Python/SMT's different array handling. This
does not invoke or add a solver and does not change the pinned original.

The initial 1,375-case Python-binding recording remains an exact byte prefix.
Its three-argument SMT call reaches a native binding parser defect, so it cannot
establish C++ SMT behavior. A separate, length-aware C++ observer adds 1,399
native cases covering all SMT flags, null-expression priority, errors/mode
changes and NUL-containing metadata. Both native recordings were repeated
twice. The existing expected outputs remain unchanged, with no tolerance,
known difference, source activation or historical gate waiver.

All 2,774 new cases match, gate passes 12/12 and four shadow modes are clean.
All 72 retained native/Rust corpora freshly match 293,734 cases; the final rebuilt
Rust replay matches 296,508 cases across 73 adapters, bound to final source and
DLL hashes. Eight affected gates pass. Workspace fmt, locked offline all-target check, warnings-denied
Clippy, 1,209 tests and debug/release builds pass. Thirty-two independent
integer and 36 ARM-program Python executions match their models, and the
public example produces result 3 for input 37.

The complete C++ fixture benchmark measures 540.111 us native versus
50.267 us Rust (10.74x), including graph/program construction, three exports,
JSON and the bridge. This does not establish application or isolated-export speed.

Consequences: Complete Python/SMT export is available from the Rust library.
The final source-bound replay and validation receipt pass; no capability is
currently claimed. DOT embeds native pointers and persistent lifter state;
its equivalence policy remains open. Solver/LLVM, lifecycle aliases and release
targets retain existing decisions. Whole-library migration is incomplete.
Subsequent work remains capability-sized under ADR-112.

## ADR-128: Deliver solver-free ARM basic-block simplification

Status: implemented and verified under the accepted continuation scope (2026-11-25).

Context: The user requested continuing rust-anything with larger migration
units. Native ARM handler routing and Python/SMT program export were delivered.
The native BasicBlock simplifier is a solver-free execution consumer, and its
snapshot, callback and liveness dependencies belong to one usable capability.

Decision: Deliver native dead-store elimination through owner and scoped
`simplify_block` APIs. Include physical CPU snapshots and exclusive tags, fresh
temporary engines/modes, donor-owned concrete callbacks and LEA refresh,
transitive register/memory and access-address liveness, native fault/exception
behavior, address sorting/rebasing and raw NOP padding. Reuse existing production
cores and one verification package, with no new registry package or unsafe code.

Preserve native ARM32 assignment's omission of Thumb/IT state. Callbacks mutate
the donor while execution reads copied CPU values; failed callbacks retain
donor suppression. The temporary engine does not inherit donor symbolic
simplification hooks or modes. Preserve duplicate-address first-match behavior,
compressed output gaps and the absence of trailing padding. The source's
UDF default-dispatch fault is now reached through common IR instead of the
previous Rust migration-range error; the new native recordings expose this
existing gap. This introduces no intentional difference from the pinned source.

The initial 1,723 recorded cases remain an exact byte prefix. Extracting private
callback scaffolding from the observer changed no expected bytes and refreshed
source provenance. Native callback errors remain JSON observations with explicit
coverage checks. Another 25 recorded transport inputs establish Python integer
token and duplicate-key behavior. Both recordings were repeated twice. No
normalization, tolerance, known difference, source activation or gate waiver.

All 1,748 new cases, four shadow modes and gate 12/12 pass. All 73 retained
native/Rust corpora freshly match 296,508 cases and all 16 affected gates pass.
Workspace fmt/check, warnings-denied Clippy, 1,223 tests and debug/release builds
pass; twelve public tests include 64 independent optimized-program integer checks.
The public example reduces three overwritten instructions to one.

The full fixture benchmark is 3,717.994 us native versus 534.395 us Rust (6.96x),
including setup, two simplifications, AST/result observation, JSON and the bridge.
This does not establish application or isolated-optimizer speed. The final
rebuilt Rust replay matches all 298,256 cases across 74 adapters, bound to final
source and DLL hashes; the combined validation receipt passes.

Consequences: Block simplification is implemented within the established native
instruction-form, copy/lifecycle and release-target boundaries. Arbitrary PC-
relative relocation equivalence is not claimed. Whole-library completion, DOT
equivalence and solver/LLVM decisions remain open. The capability claim is
complete and no capability is currently claimed. Subsequent work remains
capability-sized under ADR-112.

## ADR-129: Deliver Context concolic replay and path inspection together

Status: complete (2026-11-26).

Context: The user requested continuing rust-anything with larger migration
units after ADR-128. Symbolic execution existed, but input replay, value
inspection and path editing required callers to combine lower-level engines.

Decision: Deliver free/register/memory input updates, symbolic values,
expression/variable lookup and slicing, path queries/edits and scoped callback
entry points as one usable capability. Reuse production cores and one
characterization seam. Preserve graph-before-physical callback ordering,
native failures and original path metadata, without a solver or program rerun.

Context concolic replay and path inspection is complete under ADR-129 and
`codex-concolic-2026-11-26`. One capability includes 26 owner APIs and matching
scoped callback entry points: symbolic input updates, register/memory
reevaluation, expression/variable lookup and slicing, path queries and edits.
The binding-free example changes an input from 37 to 1 to 100 and obtains
symbolic results 42, 6 and 105 while the physical result remains 42.

All 1,111 new native cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All 74 retained native/Rust corpora freshly match
298,256 cases. Final rebuilt Rust replay matches 299,367 cases across
75 adapters, bound to final source and DLL hashes. Nine affected gates,
workspace fmt/check, warnings-denied Clippy, 1,232 tests and debug/release
builds pass. Eight public tests and 5,400 independent native integer/path
checks cover the acceptance scenarios. Production dependencies contain neither
Python nor the original Triton implementation.

Complete fixture timing is 794.584 us native versus 496.470 us Rust (1.60x), including program setup,
execution, repeated graph/path observations, JSON and the bridge. This does
not establish isolated API or application speed.

Input changes reevaluate retained ASTs and synchronize the input's original
physical location; they do not rerun the program or replace recorded taken
metadata. Callback failures preserve updated graph values before the physical
write and retain native callback suppression. Earlier recordings, source pins,
generated bindings and receipts remain intact. No tolerance, known difference
or source activation is introduced. Existing instruction-form, lifecycle,
duplicate-alias, solver/LLVM, DOT-equivalence and release-target boundaries
remain. Whole-library migration is incomplete; no capability is currently
claimed. Keep subsequent units capability-sized under ADR-112.

Consequences: The capability claim is complete. Existing native-form,
lifecycle, alias-order, DOT, solver/LLVM and target decisions remain in force.
No new registry package, source activation or behavior exception is approved.
Subsequent migration work remains capability-sized under ADR-112.

## ADR-130: Deliver Context taint inspection, propagation and callback callers

Status: complete (2026-11-26).

Context: The user requested rust-anything continuation toward the complete
migration. ADR-112 groups related APIs around a usable capability; the shared
taint engine exists but Context exposes only direct setters and engine access.

Decision: Deliver owner/scoped taint membership and expression inspection,
address/operand setters, assignment/union and ARM execution/callback callers
as one capability. Reuse the existing engines and exact native contracts.
Correct taint guards to checkTaint; keep expression queries under checkSymbolic.
Preserve original recordings, bindings and historical receipts. No new
production dependency, semantic exception, activation or target is introduced.
[Plan](context-taint-plan.md) and [contracts](research/context-taint-contracts.md).

Context taint inspection, propagation and callback callers are complete under
ADR-130 and `codex-context-taint-2026-11-26`. Owner/scoped Context APIs expose
live byte/register/expression inspection, generic/address setters and all six
assignment/union operand pairs. Native taint-engine guard errors are preserved.
The binding-free ARM caller computes 42 and observes tainted output.

All 1,870 new native cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All 75 retained native/Rust corpora freshly match
299,367 cases. The unchanged final build matches 301,237 cases across
76 adapters, bound to source, recording and DLL hashes before and after
replay. Twelve affected gates, workspace fmt/check, warnings-denied Clippy,
1,241 tests and debug/release builds pass. Eight public tests include 36
independent ARM arithmetic callers and 96 byte-range checks; the native corpus
adds 4,182 independent expression/physical-state checks.

The complete observation fixture measures 558.107 us native versus
77.302 us Rust (7.22x), including setup, execution, queries,
JSON and the bridge. This does not establish isolated API or application speed.

Initial Python missing-method and invalid-kind errors remain recorded unchanged.
A separate C++ observer exposes the omitted generic query/set and raw-range
overloads; complete observations supplement the original corpus. Callback
failures retain taint mutations and native suppression. Production shares the
existing taint/symbolic/CPU owner; its dependency closure contains neither
Python nor the original Triton implementation. No tolerance, known difference,
source activation, production dependency or historical gate waiver is added.

Whole-library migration remains incomplete. Existing finite instruction-form,
lifecycle/alias, solver/LLVM, DOT-equivalence and release-target boundaries
remain. The capability claim is complete; no capability is currently claimed.
Keep subsequent migration work capability-sized under ADR-112.

Consequences: The capability claim is complete. Subsequent work retains ADR-112
and the existing scope/compatibility decisions.

## ADR-131: Deliver manual symbolic state assignment with ARM consumers

Status: complete (2026-11-26).

Context: The user requested continuing the complete Rust migration after
ADR-130. Context lacks the manual expression-assignment entry points even
though the lower-level engines can assign expressions. Callback-aware byte
publication, physical synchronization and native errors belong together.

Decision: Deliver owner/scoped register/memory assignment and memory
symbolization queries as one usable capability under ADR-112. Reuse the
existing engines; capture branch-selected array publication separately from
current callback-mutated modes. Record the native library before Rust edits.
[Plan](symbolic-assignment-plan.md) and [primary contracts](research/symbolic-assignment-contracts.md).

Context manual symbolic state assignment and ARM consumers are complete under
ADR-131 and `codex-symbolic-assignment-2026-11-26`. Owner/scoped APIs assign a
retained expression to a parent register or memory and inspect symbolic byte
membership. The binding-free ARM example injects input + 5 into both locations,
then executes a load/add/store program: input 37 produces 84.

All 7,561 new native cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All 76 retained native/Rust corpora freshly match
301,237 cases. The unchanged final build matches 308,798 cases across
77 adapters, bound to source, recording and DLL hashes before and after
replay. All 18 affected gates, workspace fmt/check, warnings-denied Clippy,
1,256 tests and debug/release builds pass. Fourteen public tests include
84 independent ARM integer workloads; the native audit adds 17,874 independent
integer/membership checks.

Complete fixture timing is 935.355 us native versus
355.271 us Rust (2.63x), including setup, assignments,
execution, snapshots, JSON and the bridge. This is not isolated API or application speed.

Memory assignment retains descending byte publication, live source-root
replacement, branch-selected array publication, raw physical synchronization,
native errors and partial state on callback failure. Immutable registers receive
metadata changes without a physical write. Assignment does not propagate taint.
The initial binding-error corpus remains an exact byte prefix; the complete
observer supplements it. Both native recordings were repeated twice.
An additional 219 independently recorded cases include eight exact native
SET-callback lifetime checks; every recording was repeated twice.

Production reuses the existing engines and contains neither Python nor the
original Triton implementation in its dependency closure. No new production
dependency, tolerance, known difference, source activation or historical gate
waiver is introduced. Whole-library migration remains incomplete. Existing
instruction-form, lifecycle/alias, solver/LLVM, DOT and release-target boundaries
remain. The capability claim is complete; no capability is currently claimed.
Keep subsequent work capability-sized under ADR-112.

Consequences: The capability claim is complete. Subsequent work retains ADR-112
and existing scope/compatibility decisions.

## ADR-132: Deliver concrete-state transplant with ARM consumers

Status: complete (2026-11-26).

Context: The user requested continuing the complete Rust migration after
ADR-131. Native Context concrete-state assignment is still missing; CPU
snapshotting alone loses destination decoder state and callback provenance.

Decision: Deliver one capability under ADR-112, reusing the existing CPU,
symbolic and callback engines. Copy physical state and exclusive tags,
concretize destination memory/register owners, retain analysis state and
route concrete callbacks to their captured native owner. Use retained Rc
ownership for the donor; conflicting Rust borrows return an ownership error.
Characterize before implementation and test real ARM consumers.
[Plan](concrete-state-plan.md), [contracts](research/concrete-state-transplant-contracts.md).

Concrete-state transplant and ARM consumers are complete under ADR-132 and
`codex-concrete-state-2026-11-26`. Owner/scoped APIs copy physical registers,
sparse memory and exclusive tags, clear destination symbolic bindings and run
ARM32/Thumb/AArch64 consumers. The binding-free example imports register 37
and memory 5, then executes a load/add/store program producing 42.

All 2,596 new native cases match, gate passes 12/12 and four shadow modes
have zero mismatches. All 77 retained native/Rust corpora freshly match
308,798 cases. The unchanged final build matches 311,394 cases across
78 adapters, bound to source, recording and DLL hashes before/after
replay. All 21 affected gates, workspace fmt/check, warnings-denied Clippy,
1,270 tests and debug/release builds pass. Twelve public tests include 18
independent ARM integer workloads; native snapshots add 9,468 independent checks.

Complete fixture timing is 857.980 us native versus
250.037 us Rust (3.43x), including setup, symbolic
state, transplant, execution, observations, JSON and bridge. This does not
establish isolated API or application speed.

Assignment retains target Thumb/IT decoder state, modes, variables, paths,
taint and symbolic callbacks. Concrete accesses follow the callback object
captured from the source CPU, including chained copies, late registration,
donor changes and suppression on callback failure. Physical state is independent.
The safe Rust API retains its donor with Rc and reports conflicting borrows.
Pending register reads retain a physical snapshot if their CPU is replaced;
the finite recorded observations match, without a general guarantee for native
callbacks that destroy a suspended CPU or arbitrary lifecycle aliases.

The initial missing Python-method corpus remains an exact byte prefix; the
complete observer supplements it. Both native recordings were repeated twice.
Callback fixtures were separated from exported observers and both corpora were
rerecorded natively with every expected byte unchanged. Earlier artifacts,
source pins, generated bindings and receipts remain intact. No new production
dependency, tolerance, known difference, activation or historical gate waiver.

Whole-library migration remains incomplete. Existing instruction-form,
lifecycle/alias, solver/LLVM, DOT and release-target boundaries remain. This
capability claim is complete; no capability is currently claimed. Continue
with one coherent capability under ADR-112.

Consequences: The capability claim is complete; ADR-112 and existing compatibility/scope decisions remain.

## ADR-133: Deliver ARM architecture inspection and patch preparation

Status: complete (2026-11-26).

Context: Following ADR-132, Context still lacks the architecture metadata
facade and raw NOP factory needed for callers selecting ARM targets at runtime.

Decision: Deliver register inventories, parent resolution, classification,
endianness, sizes and raw NOP construction with owner/scoped callers as one
capability under ADR-112. Reuse the existing CPU/value/Instruction model;
record the pinned native implementation before changing Rust behavior.
[Plan](architecture-info-plan.md), [contracts](research/architecture-info-contracts.md).

ARM architecture inspection and patch preparation are complete under ADR-133
and `codex-architecture-info-2026-11-26`. Owner/scoped APIs expose runtime
architecture validity, endianness, sizes, register/parent inventories, ID/value
classification, parent resolution and raw NOP construction. The binding-free
example selects AArch64, ARM and Thumb at runtime, executes a prepared NOP,
preserves input 37 and advances PC by four, four and two bytes respectively.

All 11,795 new native cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All 78 retained native/Rust corpora freshly match
311,394 cases. The same final build matches 323,189 cases across
79 adapters, bound to source, recording and DLL hashes before and after
replay. All 9 affected gates, workspace fmt/check, warnings-denied Clippy,
1,280 tests and debug/release builds pass. Eight new public tests include
12 independent execution workloads; native audits add
34,706 independent invariant/arithmetic checks.

The complete fixture measures 135.323 us native versus
3.744 us Rust (36.15x), including owner setup, queries,
JSON, caller work and bridge. This does not measure isolated API or application speed.

Unconfigured queries retain native zero/false defaults and distinct guards.
Register count is the native global ID bound, not inventory length. Value-parent
lookup honors the supplied parent ID; classification uses only the supplied ID.
Inventories are owned Rust snapshots sorted by ID under the retained membership
boundary; native unordered-map and pointer-set iteration order is not promised.
The raw NOP factory leaves Thumb IT decoder state intact.

Prior artifacts, recordings, generated bindings and native source pins remain
intact. No new production dependency, tolerance, known difference, activation
or historical gate waiver is introduced. Whole-library migration remains
incomplete; instruction-form, lifecycle/alias, solver/LLVM, DOT and release-target
boundaries remain. This capability claim is complete; no capability is claimed.
Continue with one coherent capability under ADR-112.

Consequences: The capability is complete; ADR-112 and existing scope/compatibility decisions remain.

## ADR-134: Deliver Context engine lifecycle and reusable analysis sessions

Status: complete (2026-11-26).

Context: The user's continuation requests the complete accepted ARM migration.
Context still cannot represent a valid CPU after removing its analysis engines.
Native clients can preserve physical state while beginning a new analysis.

Decision: Deliver explicit engine removal/reinitialization, retained CPU and
graphs, reset integration, AST presentation controls and owner/scoped executable
callers as one capability under ADR-112. Preserve native guard ordering and
partial physical writes. [Plan](engine-lifecycle-plan.md) and
[contracts](research/engine-lifecycle-contracts.md).

Context engine lifecycle and reusable analysis sessions are complete under ADR-134
and `codex-engine-lifecycle-2026-11-26`. Owner/scoped APIs remove and reinitialize
analysis engines independently of the selected CPU, control AST representation
and reset reusable sessions. The binding-free example runs two fresh symbolic
analyses on AArch64, ARM and Thumb, preserving input 37 and producing 42 each time.

All 1,939 new native cases match; gate passes 12/12 and four shadow
modes have zero mismatches. All 79 retained native/Rust corpora freshly
match 323,189 cases. The same final build matches 325,128 cases
across 80 adapters, with source, recording and DLL hashes checked before
and after replay. All 12 affected gates, workspace fmt/check,
warnings-denied Clippy, 1,293 tests and debug/release
builds pass. Eleven public lifecycle tests include nine independently checked
execution iterations; native corpus checks add 8,208
arithmetic and lifecycle assertions. A separate repeated native supplement
checks displaced engine ownership, variable-width collisions, LEA suppression,
unconfigured guards and active Thumb IT state.

The complete fixture measures 358.021 us native versus
124.919 us Rust (2.87x), including setup, retained
graphs, rendering/lifting, callbacks, repeated analysis, observations, JSON and
the bridge. This is not an isolated API or application speed measurement.

Removing engines retains physical CPU state, Thumb decoder state, modes and
callbacks while replacing AST context. Physical writes and concrete-state
transplants commit before the missing-symbolic-engine error. Empty area writes
remain successful. Direct initialization retains the current AST and displaced
engine-owned graphs, restarting IDs with native variable-pool collisions.
Displaced Rust owners are retained until the Context drops; native leaked-owner
lifetime after Context destruction is outside the existing alias boundary.
Four unconfigured symbolic facade guards now preserve native NO_SYMBOLIC errors.

Prior artifacts, recordings, generated bindings and native source pins match
their preserved seals. During integration, one historical corpus record failed
its seal and native replay. Its anomalous bytes were archived; three independent
backups agreed byte for byte with the original seal. The shared file and its
hardlink aliases were restored from those exact bytes, with the cause still
undetermined. Preservation and native/Rust replay then passed without changing
expected behavior or verification criteria. See the integrity-repair receipt.
No production dependency, tolerance, known difference, source activation
or historical gate waiver is added. Whole-library migration remains incomplete:
instruction-form coverage, arbitrary active lifecycle/destructor aliases,
solver/LLVM inclusion, DOT equivalence and release targets retain their existing
boundaries. Native processing after engine removal dereferences null IR; this
undefined path is excluded from parity, and Rust returns its existing IR error.
This capability claim is complete; no capability is currently claimed.
Continue with one coherent capability under ADR-112.

Consequences: This capability is complete; ADR-112 and the existing compatibility/scope decisions remain.

## ADR-135: Deliver sparse memory images and range invalidation

Status: complete (2026-11-26).

Context: Context has physical area reads/writes and sparse-memory inspection,
but its public definedness and clear methods require a bounded MemoryAccess.
Native image loaders can query and invalidate arbitrary address/length ranges.

Decision: Add the missing range overloads to owner/scoped Context and exercise
loading, disassembly, execution, invalidation and reloading together under
ADR-112. Preserve native guards, wrapping arithmetic and physical-only clears.
[Plan](memory-image-plan.md), [contracts](research/memory-image-contracts.md).

Sparse memory images and range invalidation are complete under ADR-135 and
`codex-memory-image-2026-11-26`. Owner/scoped Context APIs query and clear raw
address/length ranges beyond MemoryAccess's size limit, sharing existing CPU
operations. The binding-free example loads a 96-byte image, executes input 37
to produce 42, invalidates it and reloads a patch producing 43 on AArch64, ARM
and Thumb. It executes instructions decoded from the loaded physical image.

All 2,731 new native cases match; gate passes 12/12 and four
shadow modes have zero mismatches. All 80 retained native/Rust
corpora freshly match 325,128 cases. The same final build matches
327,859 cases across 81 adapters, with source, recording
and DLL hashes checked before/after replay. All 10
affected gates, workspace fmt/check, warnings-denied Clippy,
1,301 tests and debug/release builds
pass. Six public tests include six image execution workloads; the native
supplement repeats those six independently checked workloads twice. The range
corpus adds 29,106 independent membership,
read, retained-state and partial-write checks.

Complete-fixture timing is 293.584 us native versus
103.823 us Rust (2.83x), including owner setup,
physical/symbolic memory, callbacks, range transactions, snapshots, JSON and
the bridge. It does not measure isolated APIs or application performance.

Empty ranges remain defined but require an architecture. Defined zero bytes,
holes and wrapping 64-bit addresses retain native behavior on both CPUs.
Physical clears preserve symbolic bindings, taint and exclusive tags and do
not dispatch concrete callbacks. Detached CPUs still support inspection and
invalidation. Failed reloads retain completed physical writes and native
callback suppression; missing symbolic engines fail after physical publication.

Earlier recordings, bindings, receipts and native source pins remain intact.
Callback fixtures were separated from exported observers after a gate coverage
diagnostic; the original reference/recording are archived, every expected byte
is unchanged and both native recordings were repeated twice. Callback failures
remain explicitly checked by differential cases and an independent partial-write
model. No production dependency, tolerance, known difference, source activation
or historical gate waiver is introduced.

Whole-library migration remains incomplete. Existing instruction-form,
lifecycle/alias, solver/LLVM, DOT-equivalence and release-target boundaries
remain. This capability claim is complete; no capability is currently claimed.
Continue with one coherent capability under ADR-112.

Consequences: This capability is complete; ADR-112 and the existing scope/compatibility decisions remain.

## ADR-136: Deliver explicit callback dispatch and lazy inputs

Status: complete (2026-11-26).

Context: Native Context exposes direct memory/register callback processing.
Rust exposes the AST overload, while concrete callback traversal is private.

Decision: Complete owner/scoped concrete-read dispatch and a binding-free
external input hydration workload on AArch64, ARM and Thumb under ADR-112.
Preserve local callback ownership, global-defined guards, LEA refresh, native
reentry and failure behavior. [Plan](explicit-callback-plan.md) and
[contracts](research/explicit-callback-contracts.md).

Explicit concrete callbacks and lazy ARM inputs are complete under ADR-136
and `codex-explicit-callback-2026-11-26`. Owner/scoped Context APIs dispatch
memory and register GET events directly, allowing external trace and emulator
callers to populate inputs before execution. The binding-free example loads
input 37 and memory 5 on AArch64, ARM and Thumb and produces 42.

All 4,411 new native cases match; gate passes 12/12 and four
shadow modes have zero mismatches. All 81 retained native/Rust
corpora freshly match 327,859 cases. The same final build matches
332,270 cases across 82 adapters, with source,
recording and DLL hashes checked before and after replay. All
5 affected gates, workspace fmt/check,
warnings-denied Clippy, 1,313
tests and debug/release builds pass. 10 public tests
and three public execution workloads exercise the usable entry points;
420 native program observations and
20,988 independent guard/state/arithmetic checks
validate the characterization domain.

Complete-fixture timing is 383.949 us native versus
55.060 us Rust (6.97x), including setup,
callback dispatch, observations, JSON and the bridge. This does not measure
isolated APIs or application performance.

Explicit events use the Context's own callbacks, independently of a copied
CPU's donor callback routing. They do not perform a physical read or require
an architecture. Native global-defined guards, overload errors, memory LEA
refresh, reentry and sticky failure suppression retain their native behavior.

Earlier recordings, generated bindings, receipts and native source pins remain
intact. No production dependency, tolerance, known difference, source activation
or historical gate waiver is introduced. Whole-library migration remains
incomplete; existing instruction-form, lifecycle/alias, solver/LLVM,
DOT-equivalence and release-target boundaries remain. This capability claim
is complete; no capability is currently claimed. Continue with one coherent
capability under ADR-112.

Consequences: This capability is complete; ADR-112 and the existing scope/compatibility decisions remain.

## ADR-137: Port complete modules as large migration units

Status: accepted workflow (2026-11-26).

Context: The user explicitly requests complete modules as the units of future
Rust migration because function-by-function porting is too slow and wasteful.
ADR-112 grouped APIs into capabilities, but subsequent deliveries still split
related work into small capability checkpoints. Complete-module boundaries
are now required.

Decision: Use one complete source module as each migration and delivery unit.
Include its related public APIs, internal functions, shared state, callers
and required integration, spanning tightly coupled files where appropriate.
Inventory the original module's full in-scope contract, existing Rust coverage,
missing behavior, errors and dependencies before implementation. Record one
module claim and acceptance checklist in MAP. Reuse existing implementations,
recordings and characterization adapters; adapter/crate boundaries do not
dictate the delivery size.

Functions, overloads, instruction families and individual usable scenarios
are internal implementation steps when the module contract remains unfinished.
Do not create separate plans, approvals, adapters, crates, delivery checkpoints
or full regression runs for each function/API. Within an authorized module,
continue through these steps until its accepted contract and integration are
complete. Preserve focused differential checks and affected tests during
development, expanding immediately when shared changes make impact uncertain.

At the module integration milestone, complete the contract checklist and
ADR-112's required full retained regression, workspace checks/tests/builds,
integration/shadow checks, measured map, bridge-inclusive benchmark and gates
for new/changed verification units. A module is complete only when its
in-scope contract is implemented and every required check passes. Passing
a small adapter or a single workload is supporting evidence, not completion
of the module.

Consequences: [delivery-plan.md](delivery-plan.md), [port rules](RULES.md),
MAP and HANDOFF carry this policy. Earlier small-unit stopping instructions
are historical where superseded; existing native behavior, scope decisions,
recordings and validation requirements remain. Previously completed ports do
not need to be mechanically merged. The prior custom-semantics lifecycle
suggestion must be considered within a complete IR-builder / execution-
integration module inventory rather than delivered as another API slice.
This request establishes delivery policy; it does not select a new module
implementation or change accepted behavior.

Validation: Workflow/documentation only. ADR-136 remains the latest completed
implementation, with its evidence preserved. No production source, generated
binding, dependency, native source, recording or verification runner changes;
no new Rust test, diff, gate or benchmark result is claimed.

## ADR-138: Complete the ARM IR-builder module

Status: complete (2026-11-26).

Decision: Under the user's continuation and ADR-137, complete the native
IrBuilder module for the accepted ARM scope, reusing existing semantics
routes and cores. Deliver its full contract inventory, borrowed Rust builder,
owner/scoped pre/post APIs, shared preparation/cleanup and executable custom
semantics consumers together. [Plan](ir-builder-plan.md).

Preserve native behavior, callback order, state before failures and historical
evidence. Existing source instruction/form, alias, solver/LLVM and release
boundaries remain. No new production dependency or source activation.

The complete common ARM IR-builder module is delivered under ADR-138 and
`codex-ir-builder-2026-11-26`, within the existing typed ARM contract.
`IrBuilder` borrows the configured Context; owner/scoped APIs expose native
pre/post phases, prepared instruction/block construction and shared cleanup.
Existing ARM dispatch and engine ownership are reused. Custom symbolic
register/store effects compute 37 + 5 = 42, and ordinary execution consumes
that result to produce 43 on AArch64, ARM and Thumb.

All 4,963 new native cases match; gate passes 12/12 and four
shadow modes report zero mismatches. All 82
retained native/Rust corpora freshly match 332,270
cases. The same final build matches 337,233 cases across
83 adapters, with source, recording and DLL fingerprints
checked before and after replay. All 10 affected
gates, workspace fmt/check, warnings-denied Clippy, 1,325
tests and debug/release builds pass. 10 public tests,
three standalone ARM workloads, 696 native
consumer observations and 33,240 independent checks
cover the module's declared contract.

Complete-fixture timing is 418.629 us native versus
99.802 us Rust (4.19x), including setup,
custom effects, cleanup, callback observations, caller work, JSON and bridge.
This does not measure isolated APIs or application performance.

Direct pre clears effects before a zero-address PC callback and leaves LEAs,
undefined registers and sticky metadata unchanged. Ordinary builds still
initialize LEAs before pre. Post retains native mode precedence, expression
removal, taint and garbage collection. Borrowed views retain Context ownership;
null raw-pointer constructor inputs and injected allocation failure are outside
the typed facade. Prior instruction-form, active lifecycle/alias, solver/LLVM,
DOT and release-target boundaries remain; whole-library migration is incomplete.

Historical artifacts, native sources and previous recordings remain intact.
The new recording's callback fixture extraction preserves every expected byte
and is archived with its initial source/seal and gate diagnostic. No behavior
normalization, tolerance, known difference, gate waiver, production dependency
or source activation is introduced. This module claim is complete; no next
module is claimed. Continue with complete modules under ADR-137.

## ADR-139: Port the complete ARM libc-stubs module

Status: complete (2026-11-26).

Decision: Complete the original ARM stubs module under ADR-137. Preserve the
complete AArch64 libc guest-code image and every symbol/offset, expose them
through the existing binding-free library, and integrate real memory-loaded
calls. Native `stubs.hpp` has no ARM32 libc image. x86 remains excluded.
Use existing memory and instruction engines; no new production dependency,
source activation, host execution, normalization or behavior waiver.
[Plan](libc-stubs-plan.md).

The complete ARM libc-stubs module is delivered under ADR-139 and
`codex-libc-stubs-2026-11-26`. The binding-free ARM Context library exposes the
entire original AArch64 libc guest image (79,935
bytes), all 79 symbols in native name order, wrapping
symbol relocation and independent mutable `StubImage` snapshots. Source/image
provenance and the upstream license accompany the embedded guest asset.
The native ARM32 namespace has no libc stub; x86 remains outside ADR-001.

All 958 new native cases match, including every guest byte
and every symbol; gate passes 12/12
and four shadow modes have zero mismatches.
All 83 retained native/Rust corpora freshly
match 337,233 cases. The same final build matches
338,191 cases across 84 adapters, with source,
embedded data, recording and DLL hashes checked before and after replay.
All 4 affected gates, workspace fmt/check,
warnings-denied Clippy, 1,333
tests and debug/release builds pass. Six public tests, a binding-free strlen
example, 192 native guest-call observations
and 81,855 independent data/result checks validate
the complete data contract and declared caller domain.

The eight executed guest routines are abs, atoi, ffs, memcpy, memset, strcmp,
strlen and toupper. Loading the real image and executing strlen(Ferriton)
returns 8 through the existing memory and instruction engines. Exact native
atoi sign extension and ffs's concrete result dependence are preserved.
All 79 symbol entries and the complete image are available; finite execution
cases do not establish every input to every libc routine.

The complete-fixture benchmark is 1.112 ms native
versus 2.130 ms Rust (0.52x). Rust is
1.92x slower for this measured workload.
It includes a fresh full-image load, execution, state observations, JSON and
the bridge; it does not measure isolated static lookup APIs or application
performance. This migration is delivered with that limitation recorded and
does not activate a source-language replacement.

Earlier work, historical recordings, generated bindings, receipts and native
source pins remain intact. An initial observer's absent Python count method
was corrected before Rust implementation; the initial source/recording remain
archived. A native tail-slice supplement covers the entire large image and
preserves every prior valid recorded byte as an exact prefix. No tolerance,
known difference, normalization, production dependency or gate waiver is added.
Existing instruction-form, lifecycle/alias, solver/LLVM, DOT-equivalence and
release-target boundaries remain; whole-library migration is incomplete.
This complete-module claim is closed; no next module is claimed.

Consequences: Continue with complete modules under ADR-137.

## ADR-140: Port the complete Solver module with both native SMT backends

Status: complete (2026-11-27).

Context: The user invoked rust-anything to migrate Solver and approved the
complete module plan on 2026-11-26. The retained oracle has all SMT backends
disabled, requiring a separate both-enabled reference before implementation.

Decision: Deliver safe Rust engine/model/interface ownership, custom backends,
Z3 and Bitwuzla conversions and queries, resource/evaluation/simplification
behavior and ARM Context/lifecycle/scoped callers together. Reuse the existing
shared graph and symbolic variables. Keep native Z3 4.13.3 and Bitwuzla 0.11.0
through maintained safe bindings; enable z3-sys bindgen with the matching header
to avoid its newer default enum set. Production features default off and select
Z3 first when both are enabled. No Python or original Triton fallback is present.

The entire approved [inventory](solver-plan.md) is complete.
[Checkpoint](solver-unit/CHECKPOINT.md),
[contracts/build](research/solver-contracts.md) and
[validation](solver-integration/validation.json) retain the source-bound evidence:
6,026/6,026 new cases; Solver gate 14/14; four clean shadow modes; all four feature
configurations; six affected retained gates; workspace fmt/check/Clippy,
1,347 tests and Debug/Release builds. All 84 retained adapters match 338,191
cases against native and Rust; the final 85-adapter replay totals 344,217.
The 9,922-file baseline, initial 5,046-case prefix, original source/oracle,
historical recordings/receipts and old lockfile dependency versions are preserved.

The complete-fixture bridge benchmark is 3.398 ms native versus 3.345 ms Rust
(1.016x), effectively similar. Warmed operation samples expose a Z3 simplify
slowdown: 3.360 ms native versus 6.166 ms Rust, 0.545x or 1.84x slower.
This limitation is disclosed; no application-speed or source-activation claim
is made. Other sampled operations measure 1.03–1.45x. Native resource probes,
custom ownership tests and real ARM32/Thumb/AArch64 model application support
the source inventory beyond the Python observation seam.

Solver's isolated rust-anything 5.0.0 gate requires executed original raise-line
coverage plus an exact recorded return for caught errors. The source/recording
is unchanged; negative probe tests reject false coverage. Retained gates use
their existing audited 3.3 runner to honor fingerprinted native size_sources
and the unchanged size budget. All gate checks remain active. Runner-only
repeatability/tool-selection repairs preserve each successful verifier version.
No expected output, tolerance, known difference or historical receipt is changed.

Consequences: Close claim `codex-solver-2026-11-26`. Native dependencies and
Windows-only validation are explicit. ADR-134's leaked-owner lifetime after
Context destruction and existing alias/ISA boundaries remain; LLVM, x86 execution,
new release targets and whole-library migration are not completed by this module.
No next module is claimed; continue with complete modules under ADR-137.

## ADR-141: Port the complete Synthesis module and ARM Context callers

Status: complete (2026-11-27).

Context: The user invoked rust-anything for Synthesis and approved the complete
module plan. The original implementation depends on the existing shared AST,
symbolic allocator and Solver. Its Python binding hides result ownership/time
and direct engine/table behavior, requiring independent native probes.

Decision: Deliver the direct engine, result and entry types, all 760 exact native
oracle samples, every synthesis pass and owner/scoped ARM Context integration
together. Use one binding-free `synthesis-core` crate to own the Solver dependency
without introducing an AST cycle. Preserve native candidate/map/traversal order,
temporary IDs, shared graph ownership, normal value restoration and partial-error
state. Process-wide mutable tables use safe `Arc<RwLock<_>>` ownership. Direct
engines retain substitution maps; Context creates a fresh engine each call.
Constant/opaque synthesis uses an independent Z3 solver and remains disabled
without the Z3 feature, including Bitwuzla-only builds. Existing dependencies
and native libraries are reused; production has no Python/original fallback.

The complete approved [inventory](synthesis-plan.md) is delivered.
[Checkpoint](synthesis-unit/CHECKPOINT.md),
[contracts/build](research/synthesis-contracts.md) and
[validation](synthesis-integration/validation.json) retain source-bound evidence:
1,068/1,068 exact new cases, 14/14 gate, four clean shadows, seven affected gates,
all four backend configurations, workspace fmt/check/Clippy, 1,357 tests and
Debug/Release builds. All 85 retained adapters match 344,217 cases against native
and Rust; the final 86-adapter replay totals 345,285 with unchanged source,
recording and DLL fingerprints. Fifteen native-only assertions, twelve original
MBA assertions, three ARM32/Thumb/AArch64 producer-synthesis-consumer programs,
nine live time samples per implementation and cross-thread table sharing support
the contracts beyond the adapter. The 10,114-file baseline, original 1,009-case
prefix, historical evidence and all old dependency versions/checksums are intact.

The complete-case bridge benchmark measures 3.355 ms native versus 3.422 ms Rust
(0.980x), approximately 2% slower in this run. Separate warmed successful-path
subsets measure oracle 2.476x, constant 1.035x, opaque 1.059x and children 1.048x.
Their different weighting/warmup does not replace the complete-corpus result.
The overall slowdown is disclosed; no application-speed claim or source-language
activation is made. No expectation, tolerance, known difference or semantic
normalization is added. Retained gates keep their audited size_sources-aware
runner; the new gate uses the existing strict rust-anything 5.0.0 tool. Every
check remains active, and successful verifier versions are archived.

Consequences: Close claim `codex-synthesis-2026-11-27`. Oracle matching remains
the native finite-sample heuristic. Native direct reuse followed by a no-result
call with persistent maps can dereference null; that undefined sequence is outside
safe compatibility, while Rust preserves a safe null output. Defined direct
reuse is tested. Windows x64 MSVC and existing native SMT dependencies are explicit.
Existing foreign-owner/lifecycle/reentry and ISA boundaries, LLVM, x86 execution,
new release targets and whole-library migration remain incomplete. No next
module is claimed; continue with complete modules under ADR-137.

## ADR-143: Complete the pinned ARM instruction-form compatibility module

Status: complete (2026-11-27).

Context: The user invoked rust-anything for complete ARM instruction-form
coverage and approved one complete module under ADR-137. All native dispatch
IDs already had Rust routes; route counts did not prove operand-form, prepared
alias, error or caller equivalence.

Decision: Deliver source-defined forms of the pinned Triton
`0ff0315021c416995e169334b25eb84f818caaeb` AArch64 and ARM32 semantics together,
including common IR and all six owner/scoped processing/prepared instruction
and block callers. Reuse the existing binding-free cores. Unsupported native
dispatch returns its undefined-instruction fault after common IR. Defined
prepared errors retain handler diagnostics, partial reads and mutation order;
field arithmetic follows native unsigned wrapping and AST error staging.

[Checkpoint](arm-instruction-forms-unit/CHECKPOINT.md),
[manifest](arm-instruction-forms-integration/form-manifest.json) and
[validation](arm-instruction-forms-integration/validation.json) retain
33,278 exact new cases, 14/14 gate, four clean shadow modes, 24 affected gates,
eight LLVM/Z3/Bitwuzla combinations, workspace fmt/check/Clippy, 1,368 tests
and Debug/Release builds. All 346,766 retained cases match native and rebuilt
Rust; final replay totals 380,044 across 88 adapters. Six unchanged original
tests pass, with 19 actual concrete XTN calls replayed through six Rust callers.
The 10,767-file baseline, every corpus prefix and old dependency versions are
preserved. No expected result, tolerance or known-difference exception changes.

All 267 native dispatch routes have witnesses. Native tracing matches every
original output, hits 712/717 points and records both outcomes of 278
instruction-dependent predicates. Six constructor null checks are ownership
invariants; five defensive helper labels are unreachable or preempted through
public execution APIs, with explicit source call-path reasons. These limits
are dispositions rather than artificial coverage hits. Historical gates keep
their audited size_sources-aware runner and unchanged size budget. Runner-only
receipt repairs preserve exact production/recording/DLL pins and archived
verification versions; every acceptance check remains active.

The complete bridge workload measures 618.503 microseconds native versus
394.970 microseconds Rust (1.566x). This scenario benchmark includes observation
and bridge overhead, and does not establish application-wide speed.

Consequences: Close claim `codex-arm-instruction-forms-2026-11-27`. No next
module is claimed. Compatibility covers the pinned native forms, not the
entire ARM ISA or arbitrary malformed C++ object graphs. Existing Windows-only,
native dependency and ownership/alias limitations remain. Production has no
Python/original fallback; no source activation or new platform is introduced.
