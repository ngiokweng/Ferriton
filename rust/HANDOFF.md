# Handoff

## CI failure follow-up (2026-11-28)

The continuation addresses workflow run `46120885713` at `aace29a`: Windows
selected Git's linker under forced Bash, and Linux exposed Capstone's
platform-dependent signed MOV spelling. The working-tree repair uses the
runner's default shell and preserves the recorded MOV text in Rust, with
regressions for both output paths. Read the [CI follow-up](migration-audit-r14-r15/platform/CI-FOLLOWUP.md)
for current local checks and their boundaries; receipts are under
`target/ci-repair`. Windows local acceptance passes 1,450 workspace tests,
Rust 1.97, eight backend configurations and both isolated SDK installations.
The affected adapter matches 201/201 cases and all four shadow modes after
rebuilding the unchanged native reference for its recorded Python 3.14.6 runtime.
The earlier R14/R15 JSON receipts remain historical and do
not validate this source change. These local receipts record the pre-push
checkpoint; consult GitHub Actions for runner acceptance of the repair revision.

## Current handoff: remaining R14–R15 delivery audit (2026-11-28)

The user's continuation authorizes the remaining audit items. See the
[plan](migration-audit-r14-r15-plan.md), [checkpoint](migration-audit-r14-r15/CHECKPOINT.md),
[maintained contracts](migration-audit-r14-r15/contracts.md) and
[current acceptance](migration-audit-r14-r15/validation.json). These supersede
earlier statements that R14/R15 were outside the then-active authorization.

R14 provides cross-platform SDK CI, Unix LLVM library discovery, versioned
backend setup and linked SDK runtime checks. Windows is checked locally;
Linux/macOS workflow execution and clean Windows/macOS backend deployment
remain pending. Do not call those targets validated from configuration alone.
R15 supplies the reviewed native-header/caller-test/capability denominator,
source drift checks and one acceptance entry point. Counts do not establish
equivalence of every original API or every input.

Local claim `codex-migration-audit-r14-r15-2026-11-28` is closed: 1,448 workspace
tests, eight backend combinations, sixteen public Solver tests, 1,481 unchanged
LLVM cases, twelve build-script checks, five validator regressions and both
isolated SDK installations pass. Keep the strict LLVM error-coverage failure
alongside its reviewed native trace proof; all 4,914 retained evidence files
and Cargo.lock are unchanged. R14's external runner/deployment results remain
pending; do not turn the local claim closure into all-platform completion.

Use `platform/check.py` for portable production-only validation on new hosts.
On this configured Windows host, dot-source the existing R11–R13 environment
and run `python rust/migration-audit-r14-r15/verify.py --run --offline --native-root ../Triton`.
It writes fresh evidence under R14–R15, preserving all prior recordings and
historical JSON receipts. Do not rerun old milestone writers as if they were
current output destinations. Original-language replacement, new architectures,
publication and remote workflow dispatch are separate release actions.

## Completed handoff: R11–R13 integration acceptance (2026-11-28)

The user authorized R11–R13 and explicitly selected the Rust source SDK for R13.
R11's 79-symbol execution and R13's unified crate/isolated installation passed.
The final milestone passes 592 new cases, 14/14 new gate, four shadows,
17,805 two-sided corpus cases, eleven affected gates over 20,145 unchanged
cases, 1,448 workspace tests, both build profiles and eight facade-driven
backend combinations plus public Solver consumers. Initial receipts remain
preserved in [the milestone archive](migration-audit-r11-r13/rounds/initial/preservation.json).

The user explicitly chose continued optimization rather than accepting the
initial residuals. The final complete suite measures libc execution at 1.041x
and AST-lowlevel at 1.361x native speed; all 11 workload rows pass. The new
source-bound acceptance is [validation.json](migration-audit-r11-r13/validation.json),
and the rebuilt SDK archive is verified outside the checkout with all optional
backend features. Claim `codex-migration-audit-r11-r13-2026-11-28` is complete;
R14/R15 remain separate.

Use [plan](migration-audit-r11-r13-plan.md), [contracts](migration-audit-r11-r13/CONTRACTS.md),
[checkpoint](migration-audit-r11-r13/CHECKPOINT.md), [performance](migration-audit-r11-r13/PERFORMANCE-r12-optimized-candidate.md)
and the rust-anything skill. Current reference is clean `D:/Github/Triton` at the
old 0ff0315 pin; retain the separately accepted R01 MOV corrections. No original
recording, tolerance, test floor or known difference may be weakened. R14/R15
and Python/C++ interface replacement remain outside this authorization.


## Latest completed handoff: Migration audit R04–R10 (ADR-145, 2026-11-27)

The authorized audit wave is complete. Claim
`codex-migration-audit-r4-r10-2026-11-27` is closed; no next module is claimed.
See [checkpoint](migration-audit-r4-r10/CHECKPOINT.md),
[plan](migration-audit-r4-r10-plan.md),
[contracts](migration-audit-r4-r10/CONTRACTS.md) and
[validation](migration-audit-r4-r10/validation.json).

R04 exposes low-level AST graph operations and fixes raw-cycle cleanup. R06
aligns the actual Capstone source to 5.0.7 while preserving binding versions,
and fixes AArch64 long-buffer decoded-byte snapshots. R07/R08 add native
exceptional callback and populated mixed-architecture assignment evidence,
plus explicit ownership tests. R09 adds native-slot container editing and
local-address effect ordering. R10 provides lossless metadata byte APIs through
storage, lookup, hashing, copying, callbacks, converters and output; existing
UTF-8 APIs remain available. R05 was already complete under ADR-143.

Final target acceptance covers 96 adapters / 395,820 case replays, including
385,516 retained inputs and 10,304 new cases. All old recordings still match
their original native pin. The 168 previously authorized MOV corrections
retain independent repeated current-native proof and unchanged historical
conflict receipts. New module gates pass 12/14/12/14/12 checks with four clean
shadow modes each; strict v5 size-only failures remain archived where the
audited source-aware runner accounts for substantive C++ behind Python loaders.
Twenty affected adapters pass 244 gate checks / 38,188 cases. Workspace
fmt/check/Clippy, 1,423 tests, Debug/Release builds, eight LLVM/Z3/Bitwuzla
configurations and public Solver converter tests pass with final source pins.

Rust retains active captures through return, releases retired engines at
Context drop and retains donor owners with checked borrowing. These differ
from measured native lifetimes. Raw Vec edits, uninitialized native copied
Thumb and cross-process allocation pointer order retain explicit boundaries.
Borrowed text views replace invalid UTF-8; fallible String renderers reject it,
while byte APIs preserve the stream. The AST low-level fixture is about 32%
slower; other fixture timings are in the checkpoint and do not establish
application speed. Validation remains Windows x64 MSVC. Production introduces
no source activation or original-language fallback. Preserve the intentional
local capstone-sys source exception and all historical evidence. Stop here;
R11–R15 require later work outside this authorization.

## Previous completed handoff: ARM instruction-form compatibility (ADR-143, 2026-11-27)

The complete approved ARM instruction-form module is delivered. Claim
`codex-arm-instruction-forms-2026-11-27` is closed; no next module is claimed.
See [checkpoint](arm-instruction-forms-unit/CHECKPOINT.md),
[plan](arm-instruction-forms-plan.md),
[form manifest](arm-instruction-forms-integration/form-manifest.json) and
[validation](arm-instruction-forms-integration/validation.json).

The pinned 175 AArch64 and 92 ARM32/Thumb routes have source-derived form,
boundary, prepared-alias/error and public caller witnesses. Production now
returns native undefined-instruction faults after common IR, preserves
modified-immediate and REV16 error staging, and reproduces field zero-width,
overflow and unsigned-wrap diagnostics with partial read effects.

33,278/33,278 new cases, 14/14 gate, four clean shadows, 24 affected retained
gates, eight backend combinations, workspace fmt/check/Clippy, 1,368 tests
and Debug/Release builds pass. Independent native/Rust replay totals
380,044 across 88 adapters, including all 346,766 retained cases. Six
unchanged original tests pass; 19 actual concrete XTN calls replay through
all six Rust callers. The 10,767-file baseline, all corpus prefixes, original
sources/runtime and existing dependency versions/checksums are preserved.

Tracing matches all original outputs, hits 712/717 source points and records
both outcomes of 278 instruction-dependent predicates. Six constructor
null guards are ownership invariants; five defensive helper labels have
explicit preemption/unreachability reasons. The scope is the pinned native
implementation, not broader ARM ISA support or arbitrary malformed objects.
The full bridge corpus measures 618.503 microseconds native versus 394.970
microseconds Rust (1.566x). Existing Windows-only and lifetime/alias limits
remain. Production has no Python/original fallback or source activation.

## Latest completed handoff: Complete LLVM conversion and simplification (ADR-142, 2026-11-27)

The complete approved LLVM module is delivered. Claim
`codex-llvm-2026-11-27` is closed; no next module is claimed.
See [checkpoint](llvm-unit/CHECKPOINT.md), [plan](llvm-plan.md),
[implementation/build contracts](research/llvm-implementation.md) and
[validation](llvm-integration/validation.json). Both direct converters,
persistent modules/name caches, target-independent O3, stream/expression
exports and owner/scoped ARM Context callers reuse the existing AST/registry.
Reverse results preserve native top-level null with `Option<NodeHandle>`.

1,481/1,481 new cases, 14/14 gate, four clean shadow modes, eight affected
gates and all eight LLVM/Z3/Bitwuzla configurations pass. Workspace
fmt/check/Clippy, 1,363 tests and Debug/Release builds pass. The independent
native/Rust replay totals 346,766 across 87 adapters, including all 345,285
retained cases. The 10,306-file baseline, original 958-case prefix and old
dependency versions/checksums remain intact. 282 direct API scenarios,
three enabled original tests (50 actual captured calls) and three real ARM
producer/conversion/consumer programs complete the contract evidence.

The complete bridge corpus is 404.044 microseconds native versus 179.918
microseconds Rust per call (2.246x). Warmed successful raw/O3/reverse subsets
are 5.425x/3.287x/2.992x with different case weights. These are scenario/bridge
measurements; no application-speed claim or source activation is made.

Production defaults to LLVM off and has no Python/original fallback.
Dot-source `llvm-fixtures/dev-env.ps1`; run `python rust/llvm-unit/verify.py`.
Inkwell 0.11.0 uses LLVM 20.1.8 via dynamic LLVM-C; keep the DLL on PATH.
The isolated original reference uses matching MT static LLVM libraries.
Historical disabled/SMT oracles, recordings and successful verifiers remain
unchanged. Native uninitialized limbs, nested null dereferences and invalid
zero-width LLVM construction remain outside defined compatibility. Other
platforms, general control-flow lifting, JIT and whole-library migration
remain outside this module. Continue only with another authorized module.

## Previous handoff: Complete Synthesis (ADR-141, 2026-11-27)

The complete approved Synthesis module is delivered. Claim
`codex-synthesis-2026-11-27` is closed; no next module is claimed.
See [checkpoint](synthesis-unit/CHECKPOINT.md),
[contracts/build](research/synthesis-contracts.md),
[plan](synthesis-plan.md) and [validation](synthesis-integration/validation.json).
The binding-free core ports the direct engine/result/helpers, all 760 oracle
samples, every synthesis pass and persistent substitution state. Owner/scoped
Context callers reuse the shared AST/registry and existing Solver.

1,068/1,068 exact new cases, 14/14 gate, four clean shadows, seven affected
gates, four feature configurations, 1,357 workspace tests and Debug/Release
builds pass. All 344,217 retained cases pass native/Rust; the final 86-adapter
replay totals 345,285 with current source/recording/DLL seals. The 10,114-file
baseline, original 1,009-case prefix and dependency versions/checksums are intact.
Native-only result/table/state probes, three actual ARM producer/consumer
programs, nine live timing samples per implementation and process-wide table
sharing checks complete the contract evidence.

The complete-case bridge benchmark is 3.355 ms native versus 3.422 ms Rust
(0.980x): about 2% slower in this run. Warmed successful-path subsets measure
1.035–2.476x and have different weighting. No application-speed claim or
source-language activation is made.

Production defaults to no SMT backend. Enable `z3` for constant and opaque
passes; oracle/children synthesis works without it. Direct engines retain
substitution maps; Context creates a fresh engine with its own default solver
each call. Tables are shared process-wide through `Arc<RwLock<_>>`.
Use `solver-fixtures/dev-env.ps1` and the checkpoint driver, preserving the
historical disabled oracle and separate Python 3.12 enabled oracle. Historical
verifiers remain unchanged; the current runner archives every successful version.

Native direct reuse followed by a no-result call with persistent maps can
dereference null and remains outside safe compatibility. Existing foreign-owner/
lifecycle/reentry and ISA boundaries, LLVM, x86 execution, other platforms and
whole-library migration remain open. Continue only with another authorized
complete module.

## Previous handoff: Complete Solver engine (ADR-140, 2026-11-27)

The complete approved Solver module is delivered. Claim
`codex-solver-2026-11-26` is closed; no next module is claimed.
See [checkpoint](solver-unit/CHECKPOINT.md),
[contracts/build](research/solver-contracts.md),
[plan](solver-plan.md) and [validation](solver-integration/validation.json).
Both native backends are implemented through safe Rust bindings, including
model/interface/engine ownership, complete conversions, queries/resources,
evaluation/Z3 simplification and ARM Context/lifecycle/scoped callers.

6,026/6,026 exact new cases, 14/14 Solver gate, four clean shadows, six
affected gates, four feature configurations, 1,347 workspace tests and
Debug/Release builds pass. All 338,191 retained cases pass native/Rust;
the final 85-adapter replay totals 344,217. The 9,922-file baseline and old
dependency versions are preserved. The bridge benchmark is effectively
similar overall (1.016x), but warmed Z3 simplification is 1.84x slower.

Production defaults to no backend; enable `z3` and/or `bitwuzla` on Context.
Use the exact native Z3 4.13.3 header with z3-sys bindgen, and Bitwuzla 0.11.0.
The separate both-enabled oracle uses Python 3.12.9; historical replay keeps
the disabled Python 3.14.6 oracle unchanged. The independent Solver gate
tool proves caught raises at their original lines; retained gates keep
their fingerprinted size_sources-aware historical runner. No tolerance,
known difference, historical receipt rewrite or source activation is added.

Run the checkpoint commands after dot-sourcing `solver-fixtures/dev-env.ps1`.
Retained leaked-owner lifetime after Context destruction, other existing
alias/ISA boundaries, LLVM, x86 and additional platforms remain outside scope.
Whole-library migration is incomplete; continue only with another authorized
complete module.

## Previous handoff: Complete ARM libc stubs (ADR-139, 2026-11-26)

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

[Checkpoint](libc-stubs-unit/CHECKPOINT.md) | [Validation](libc-stubs-integration/validation.json).

## Previous handoff: Complete ARM IR-builder module (ADR-138, 2026-11-26)

Load rust-anything, [port rules](RULES.md) and [delivery-plan.md](delivery-plan.md).
[Checkpoint](ir-builder-unit/CHECKPOINT.md) | [Validation](ir-builder-integration/validation.json).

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

## Previous handoff: Complete-module migration (ADR-137, 2026-11-26)

Load rust-anything, [port rules](RULES.md) and
[delivery-plan.md](delivery-plan.md). The user explicitly requires a complete
module as each large migration unit. ADR-137 supersedes the smaller delivery
boundaries in earlier handoffs, retaining exact behavior and ADR-112's
test-impact cadence.

Inventory the next whole source module: its public/internal entry points,
existing Rust coverage, missing behavior, shared state, callers and integration.
Record one module claim and acceptance checklist in [MAP.md](MAP.md). Within
an authorized module, continue through functions and APIs without separate
plans, approvals or delivery checkpoints. Use focused differential and
affected tests while developing; complete full regression, benchmarks,
shadows and required gates at the module integration milestone.

The earlier custom instruction-semantics lifecycle candidate below is an
internal part of a full IR-builder / execution-integration module inventory,
not the next standalone delivery. Its exact module boundary remains to be
settled from source. This workflow update claims no module and adds no Rust
implementation or validation result. ADR-136 remains the latest completed
implementation; its evidence below is retained.

## Previous handoff: Explicit concrete callbacks complete (ADR-136, 2026-11-26)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
[Checkpoint](explicit-callback-unit/CHECKPOINT.md) | [Validation](explicit-callback-integration/validation.json).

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

Next candidate, not claimed: custom instruction-semantics lifecycle. Native
`IrBuilder::preIrInit`/`postIrInit` are public at
`oracle-native/triton-pinned/src/libtriton/includes/triton/irBuilder.hpp:103`
and `:106`. Rust's corresponding helpers in `arm-context-core/src/execution.rs`
remain private. Deliver preparation, existing custom register/memory effects,
postprocessing and an ARM consumer together. Separate native pre-IR work from
LEA preparation: Rust's current `pre_execution_ir` includes both, while native
`preIrInit` does not. Recharacterize before exposing that boundary. This is an
inventory suggestion, not a new claim or an approved behavior change.

## Previous handoff: Sparse memory images complete (ADR-135, 2026-11-26)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
[Checkpoint](memory-image-unit/CHECKPOINT.md) | [Validation](memory-image-integration/validation.json).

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

## Previous handoff: Context engine lifecycle complete (ADR-134, 2026-11-26)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
[Checkpoint](engine-lifecycle-unit/CHECKPOINT.md) | [Validation](engine-lifecycle-integration/validation.json).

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

## Previous handoff: ARM architecture inspection complete (ADR-133, 2026-11-26)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
[Checkpoint](architecture-info-unit/CHECKPOINT.md) | [Validation](architecture-info-integration/validation.json).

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

## Previous handoff: Concrete-state transplant complete (ADR-132, 2026-11-26)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
[Checkpoint](concrete-state-unit/CHECKPOINT.md) | [Validation](concrete-state-integration/validation.json).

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

## Previous handoff: Context symbolic assignment complete (ADR-131, 2026-11-26)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
[Checkpoint](symbolic-assignment-unit/CHECKPOINT.md) | [Validation](symbolic-assignment-integration/validation.json).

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

## Previous handoff: Context taint capability complete (ADR-130, 2026-11-26)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
[Checkpoint](context-taint-unit/CHECKPOINT.md) | [Validation](context-taint-integration/validation.json).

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

## Previous handoff: Context concolic replay complete (ADR-129, 2026-11-26)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
[Checkpoint](concolic-unit/CHECKPOINT.md) | [Validation](concolic-integration/validation.json).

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

## Previous handoff: ARM block simplification complete (ADR-128, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
Completed claim `codex-block-simplification-2026-11-25` covers solver-free
dead-store elimination, snapshots, donor callbacks, transitive/address liveness,
padding and owner/scoped Context APIs as one capability.
[Checkpoint](block-simplification-unit/CHECKPOINT.md).

All 1,748 new cases match, gate is 12/12, four shadows have zero mismatches
and all 16 affected gates pass. All 73 retained native/Rust corpora freshly
match 296,508 cases. Final rebuilt Rust replay matches 298,256 cases across
74 adapters, bound to final source and DLL hashes; the
[validation receipt](block-simplification-integration/validation.json) passes.
Workspace fmt/check, warnings-denied Clippy, 1,223 tests and debug/release builds
pass. The binding-free public example reduces three writes to one.

The full bridge-inclusive fixture measures 3,717.994 us native versus
534.395 us Rust (6.96x), including setup, two simplifications, observations
and JSON; this does not establish application speed. The original 1,723-case
prefix remains exact; 25 transport cases add integer-token/duplicate-key coverage.

Native ARM32 CPU assignment omits Thumb/IT state, so a Thumb owner still
simplifies with a fresh ARM decoder. Concrete callbacks act on the donor;
temporary execution reads copied CPU values. UDF now returns its native fault
through common IR. Existing instruction-form, lifecycle/suspended-alias, DOT,
solver/LLVM and release-target boundaries remain. Whole-library migration is
incomplete. No capability is currently claimed; keep future units capability-sized.

## Previous handoff: Symbolic program export complete (ADR-127, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
Completed claim `codex-symbolic-export-2026-11-25` covers complete Python/SMT program
export, transitive SSA/declarations, owner/scoped callers and ARM workloads.
[Checkpoint](symbolic-export-unit/CHECKPOINT.md).

All 2,774 new cases match, gate is 12/12, four shadows have zero mismatches,
and all 72 retained native/Rust corpora freshly match 293,734 cases.
Eight affected gates and the full 1,209-test workspace milestone pass.
The final rebuilt Rust replay matches 296,508 cases across 73 adapters,
bound to final source and DLL hashes. The [validation receipt](symbolic-export-integration/validation.json)
passes. No capability is currently claimed.

Sixty-eight independent integer/ARM Python checks and the runnable public
example pass. Full C++ fixture timing is 540.111 us native versus 50.267 us Rust
(10.74x), including setup, exports, JSON and bridge; this does not establish application speed.

The initial Python binding's three-argument SMT error remains recorded.
A separate C++ observer supplies complete SMT flag/null/NUL coverage without
changing the pinned original or earlier expected outputs. Whole-library migration
remains incomplete. DOT equivalence, solver/LLVM and existing lifecycle/release
decisions retain their boundaries; keep future units capability-sized.

## Previous handoff: F4k complete (ADR-126, 2026-11-25)

[Checkpoint](arm32-completion-unit/CHECKPOINT.md) | [Validation](arm32-completion-integration/validation.json).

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

AArch64 has Rust routes for all 175 native-dispatched instruction IDs and
ARM32/Thumb for all 92, subject to the finite recorded-form boundaries and
explicit native source/decoder limits. This completes native ARM instruction
handler routing, not the whole library. Solver/LLVM integration, lifecycle
aliases and release-target decisions retain their existing boundaries.
No capability is currently claimed; continue with one coherent capability
under ADR-112 after the next user continuation.

## Previous handoff: F4j complete (ADR-125, 2026-11-25)

[Checkpoint](arm32-memory-unit/CHECKPOINT.md) | [Validation](arm32-memory-integration/validation.json).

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

AArch64 retains routes for all 175 native-dispatched IDs (ADR-124's finite
form limits still apply). ARM32 now routes 77 of 92 native-dispatched IDs.
F4j is complete; the 15 open ARM32 IDs are ADR, LDM/STM/STMIB/PUSH/POP,
TBB/TBH, PKHBT/PKHTB, SMLABB/SMLABT/SMLATB/SMLATT and UMAAL. Inventory a
coherent stack/multi-register or packed-integer capability next. Whole-library
migration remains incomplete; no capability is currently claimed. Solver/LLVM,
lifecycle aliases and release-target decisions retain their existing boundaries.

## Previous handoff: F4i complete (ADR-124, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
[Checkpoint](aarch64-simd-unit/CHECKPOINT.md) | [Validation](aarch64-simd-integration/validation.json).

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

F1-F3 and F4a-F4i are delivered. Static source inventory finds Rust routes for
all 175 instruction IDs in the pinned native AArch64 dispatch. This is handler
routing coverage, not all-encoding or arbitrary prepared-operand conformance.
The recorded forms and explicit native errors remain the supported boundary.
Native-unsupported SIMD families (including LD1/LD2, DUP, XTN2 and floating
arithmetic), PAC/AUT aliases, PSTATE and LDAXP/STLXP remain source/decoder limits.
Remaining ARM32/Thumb families can be inventoried for the next capability;
solver/LLVM, lifecycle aliases and new release targets retain existing decisions.
Whole-library migration is incomplete. No capability is currently claimed.

Reproduce with `aarch64-simd-unit/verify.py`; preserve historical evidence.

## Previous handoff: F4h complete (ADR-123, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
[Checkpoint](aarch64-system-unit/CHECKPOINT.md) | [Validation](aarch64-system-integration/validation.json).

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

F1-F3 and F4a-F4h are delivered. AArch64 remains the priority before further
ARM32/Thumb work. Remaining native AArch64 scope is SIMD, including LD3/LD4
structure loads, MOVI/FMOV/UMOV/XTN and vector forms of shared handlers.
Inventory decoder/oracle forms before claiming that capability. Native-unsupported
PAC/AUT aliases, PSTATE forms and LDAXP/STLXP remain explicit source/decoder
limits. Solver/LLVM, lifecycle aliases and new release targets retain their
existing decisions. Whole-library migration is incomplete.

No capability is currently claimed. Continue with one complete SIMD capability.
Reproduce with `aarch64-system-unit/verify.py`; preserve historical evidence.

## Previous handoff: F4g complete (ADR-122, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
F4g is complete under `codex-f4g-2026-11-25`.
[Checkpoint](aarch64-memory-unit/CHECKPOINT.md) |
[Validation](aarch64-memory-integration/validation.json).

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

F1-F3 and F4a-F4g are delivered. The current priority is completion of
AArch64 before further ARM32/Thumb porting, using capability-sized units.
Remaining AArch64 groups include ADR/ADRP, system/barrier/fault behavior,
authentication/control forms and SIMD (including LD3/LD4 structure loads and
vector forms of shared handlers). Source and oracle/decoder support must be
inventoried before claiming each group. LDAXP/STLXP have enum values but no
native dispatch. Solver/LLVM, active lifecycle aliases and new release targets
retain their existing scope decisions. Whole-library migration is incomplete.

Continue with one coherent AArch64 capability. Keep further ARM32/Thumb work
deferred until AArch64 is complete. No capability is currently claimed.
Reproduce with `aarch64-memory-unit/verify.py`; preserve historical recordings,
bindings and receipts. No activation, known difference or tolerance.

## Previous handoff: F4f complete (ADR-121, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
F4f is complete under `codex-f4f-2026-11-25`.
[Checkpoint](arm-field-unit/CHECKPOINT.md) | [Validation](arm-field-integration/validation.json).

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

F1-F3 and F4a-F4f are delivered. Remaining memory handlers, further scalar/DSP
families and SIMD remain open, along with solver/LLVM, active lifecycle aliases
and new release targets. Whole-library migration is incomplete. Continue with
one coherent workload capability under ADR-112 and rust-anything.

Reproduce with `arm-field-unit/verify.py` as in its checkpoint. Preserve historical
sources, recordings, bindings and receipts; reproducible Cargo caches are excluded.
No activation, known difference or tolerance. Current semantic and finite-form
limits are in the checkpoint; no capability is currently claimed.

## Previous handoff: F4e complete (ADR-120, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
F4e is complete under `codex-f4e-2026-11-25`.
[Checkpoint](arm32-integer-unit/CHECKPOINT.md) |
[Validation](arm32-integer-integration/validation.json).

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

F1-F3 and F4a-F4e are delivered. General bitfields, further ARM32 scalar/DSP
handlers, remaining memory handlers and SIMD remain open. Solver/LLVM,
active lifecycle/suspended aliases and new targets remain open.
Whole-library migration is incomplete. Continue with one coherent workload
capability under ADR-112 and rust-anything, keeping related handlers together.

Reproduce with `arm32-integer-unit/verify.py` as in its checkpoint.
Preserve historical recordings, bindings, receipts and entry before-images.
No activation, known difference or historical receipt exception.

## Previous handoff: F4d complete (ADR-119, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
F4d is complete under `codex-f4d-2026-11-25`.
[Checkpoint](aarch64-comparison-unit/CHECKPOINT.md) |
[Validation](aarch64-comparison-integration/validation.json).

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

F1-F3 and F4a-F4d are delivered. Remaining F4 families include ARM32
logical/other shifts and additional arithmetic, general bitfields, other memory
handlers and SIMD. Solver/LLVM, active lifecycle/suspended aliases and new
targets remain open. Whole-library migration is incomplete. Continue with one
coherent workload capability under ADR-112 and rust-anything.

Reproduce with `aarch64-comparison-unit/verify.py` as in its checkpoint.
Preserve historical recordings, bindings, receipts and entry before-images.
No activation, known difference or historical receipt exception.

## Previous handoff: F4c complete (ADR-118, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
F4c is complete under `codex-f4c-2026-11-25`.
[Checkpoint](aarch64-select-unit/CHECKPOINT.md) |
[Validation](aarch64-select-integration/validation.json) |
[Measured map](aarch64-select-integration/PORT_MAP.md).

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

F1-F3 and F4a-F4c are delivered. Remaining F4 families include ARM32
logical/other shifts and additional arithmetic, general bitfields, conditional
comparisons, other memory handlers and SIMD. Solver/LLVM, active lifecycle/
suspended aliases and new targets remain open. Whole-library migration is
incomplete. Continue with one coherent workload capability under ADR-112
and rust-anything.

Reproduce with `aarch64-select-unit/verify.py` as in its checkpoint.
Preserve historical recordings, bindings, receipts and entry before-images.
The preservation receipt records one regenerated historical Cargo cache rlib.
No source/observation/receipt exception, activation or known difference.

## Previous handoff: F4b complete (ADR-117, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md).
F4b AArch64 arithmetic programs is complete under `codex-f4b-2026-11-25`.
[Checkpoint](aarch64-arithmetic-unit/CHECKPOINT.md) |
[Validation](aarch64-arithmetic-integration/validation.json) |
[Measured map](aarch64-arithmetic-integration/PORT_MAP.md).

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

F1-F3, F4a and F4b are delivered. Remaining F4 families include ARM32
logical/other shifts and additional arithmetic, general bitfields, conditional
selects, other memory handlers and SIMD. Solver/LLVM, active lifecycle/suspended
aliases and new targets remain open. Whole-library migration is incomplete.
Continue with one coherent workload capability under ADR-112 and rust-anything.

Reproduce with `aarch64-arithmetic-unit/verify.py` as in its checkpoint.
Preserve historical recordings, bindings, receipts and entry before-images.
The preservation receipt identifies one changed generated F4a Cargo cache rlib;
no historical source/observation is exempted. No activation or known difference.

## Previous handoff: F4a complete (ADR-116, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md). F4a, AArch64 bit
manipulation programs, is complete under `codex-f4a-2026-11-25`.

[Checkpoint](aarch64-bitops-unit/CHECKPOINT.md) |
[Validation](aarch64-bitops-integration/validation.json) |
[Measured map](aarch64-bitops-integration/PORT_MAP.md).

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

F1-F3 and F4a are delivered. F4's other ARM instruction families remain
open, including ARM32 logical/other shifts, arithmetic/multiply/divide,
general bitfields, conditional selects, additional memory handlers and SIMD.
Solver/LLVM, active lifecycle/suspended aliases and new targets remain open.
Whole-library migration is incomplete. Continue with one coherent workload
capability under ADR-112 and load rust-anything.

Reproduce with `aarch64-bitops-unit/verify.py` as documented in its checkpoint.
Preserve the sealed native observations, historical receipts and entry dirty
boundary. No known differences, tolerances or source activation were introduced.

## Previous handoff: F3 complete (ADR-115, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md). F3, ARM32/Thumb
program execution, is complete under `codex-f3-2026-11-25`. F1-F3 are the
three completed execution capabilities.

[Checkpoint](arm32-execution-unit/CHECKPOINT.md) |
[Validation](arm32-execution-integration/validation.json) |
[Measured map](arm32-execution-integration/PORT_MAP.md).

Public Rust owner/scoped instruction and block processing/prepared APIs now
execute coherent ARM/Thumb integer, word-memory and conditional-control
programs, including IT and bidirectional mode-switch call/return. Preserve
native conditional ITE/taint, PC/LR/callback order and CBNZ taken quirks.
The checkpoint states exact forms, oracle boundaries and finite coverage.

All 13,663 new cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All 60 retained adapters freshly match
124,912 cases. Affected F1/F2/NOP/ARM32 gates pass 12/12;
the measured map has 61 adapters/138,575 cases with unchanged recording
source pins. Fourteen public capability tests, two shift tests and one
transport test join 1,008 passing workspace tests; fmt/check/Clippy and
debug/release builds pass. Isolated fixture averages are 386.761 us
native versus 260.136 us Rust, 1.49x including setup, observations,
JSON, traversal and bridge. This is not an application-speed claim.

F4, remaining ARM execution coverage, is next proposed and unclaimed. Use
one capability claim/delivery under ADR-112. Other handlers, solver/LLVM,
suspended aliases/active lifecycle and new targets remain open. Reproduce
with `arm32-execution-unit/verify.py` as documented in the checkpoint.
Preserve historical artifacts and the entry dirty boundary. ADR-029's
equivalent-key effect membership rule stabilizes the new observations;
the preflight is retained. No known difference, tolerance or source
activation was introduced.

## Historical handoffs

### F2 complete (ADR-114, 2026-11-25)

Load rust-anything and [delivery-plan.md](delivery-plan.md). F2, AArch64
conditional execution paths, is complete under `codex-f2-2026-11-25`.
F1 and F2 are the two completed execution capabilities.

[Checkpoint](aarch64-controlflow-unit/CHECKPOINT.md) |
[Validation](aarch64-controlflow-integration/validation.json) |
[Measured map](aarch64-controlflow-integration/PORT_MAP.md).

Existing owner/scoped instruction and block processing/prepared APIs now
execute B/B.cond, BL/BLR/BR/RET, CBZ/CBNZ, TBZ/TBNZ and TST. Binding-free
programs follow concrete PC across compare/test diamonds, calls/returns
and bounded loops, retaining symbolic paths, taint, effects and partial
callback failures. RET adds no path, unconditional B does not mark taken,
and false conditions preserve an existing true taken flag. Calls publish
LR and PC before taint; paths use the actual returned expression.

All 6,811 new cases match; gate passes 12/12 and four shadow modes have
zero mismatches. All 59 retained adapters freshly match 118,101 cases;
F1/NOP affected gates also pass 12/12. The map has 60 adapters/124,912 cases.
Thirteen public capability tests and one transport test join 991 passing
workspace tests; fmt/check/Clippy and debug/release builds pass. Isolated
fixture averages are 684.274 us native versus 153.525 us Rust, 4.46x with
observations, JSON and bridge, not application speed. The checkpoint
explains the prepared-block oracle decomposition and finite coverage.

F3, ARM32/Thumb program execution, is next proposed and unclaimed.
Remaining handlers, pointer-authenticated branches, conditional selects,
solver/LLVM, active lifecycle/suspended aliases and new targets stay open.
Keep one capability per claim/delivery under ADR-112. Reproduce with
`aarch64-controlflow-unit/verify.py` as documented in its checkpoint.
Preserve historical recordings/bindings/receipts and the existing dirty
entry boundary; the current verifier rebinds retained helpers in memory
and gates affected adapters in isolated copies. No source activation,
tolerance or known-difference exception was introduced.


### F1 complete (ADR-113, 2026-11-25)

Load rust-anything and read [delivery-plan.md](delivery-plan.md) on the
next implementation task. F1, AArch64 integer data-flow blocks, is complete
under claim `codex-f1-2026-11-25`.

[Checkpoint](aarch64-dataflow-unit/CHECKPOINT.md) |
[Validation](aarch64-dataflow-integration/validation.json) |
[Measured map](aarch64-dataflow-integration/PORT_MAP.md).

The plain Context now supplies instruction/BasicBlock processing and
prepared semantics, with matching scoped delegates, for integer moves,
ADD/SUB/flag aliases, LDR/STR and NOP. A public Rust consumer can load,
compute and store symbolized/tainted data without Python. Shared live
factories preserve full-block decode order, C/N/V/Z/PC and writeback order,
callback nesting and partial errors, without whole Instruction/Context
clones. Existing NOP APIs retain their behavior.

All 5,206 new cases match; gate passes 12/12; four shadow modes have zero
mismatches. All 58 retained native/Rust adapters freshly match 112,895
cases. The measured map has 59 adapters/118,101 cases. Fourteen public
capability tests and one transport test join 977 passing workspace tests;
fmt, locked offline all-target check, warnings-denied Clippy and debug/
release builds pass. Isolated fixture timing is 713.045 us native versus
181.413 us Rust (3.93x), including observations/JSON/bridge, not application
speed. See the checkpoint for oracle decomposition and finite coverage.

F2, AArch64 conditional paths, is next proposed and unclaimed: integrate
branches/calls/returns, PC, comparisons, paths and taint around bounded
multi-block program workloads using these same APIs. Other native handlers,
SIMD, general ARM32/Thumb execution, solver/LLVM and new targets remain
open. Existing safe borrowing and incomplete-migration errors remain
explicit; no full ISA support is claimed.

Follow ADR-112: one capability per claim/delivery; related APIs, callers
and required integration move together. Run affected tests/diffs during
development and full retained/workspace/gate regression at integration
milestones. Do not restore per-wrapper or per-overload planning gates.
Reproduce F1 using aarch64-dataflow-unit/verify.py as in its checkpoint;
keep build and DLL-loaded phases in separate processes. Historical
recordings, generated bindings and verification receipts retain bytes.

ADR-111 completes the approved ADR-110 NOP/common IR unit (2026-11-25),
claim `codex-ir-nop-2026-11-25` (done).

[Checkpoint](ir-nop-unit/CHECKPOINT.md) |
[Validation](ir-nop-integration/validation.json) |
[Preservation](ir-nop-integration/AUDIT.md) |
[Measured map](ir-nop-integration/PORT_MAP.md).

Owner process_nop/build_nop_semantics now use the live InstructionHandle
and actual CPU. Real symbolic PC allocation/assignment, physical writes,
PC untaint, force=true LEA, old-effect clearing, zero-label reads, sticky
instruction taint and common post-IR are implemented. ONLY_ON_SYMBOLIZED
takes priority and filters effect nodes independently from expression roots.
Native invalid type 0 returns fault 3 and still postprocesses. Errors retain
completed IDs, owners, physical writes, attachment and suppression state.

Known non-NOP types return the approved explicit migration-unit error
before common IR mutations; process decoding updates survive. Short
fallible handle borrows use the approved NOP diagnostic, and processing
retains the 16-byte buffer guard. No whole Instruction/Context is cloned,
no production dependency is added, and no general execution API is claimed.

New diff is 3,087/3,087, including all 2,876 frozen inputs; gate passes
12/12. Four shadow modes, 21 binding-free tests, three bridge tests and
24 extra transport cases pass. Native rechecks cover 2,780 complete
compositions, 27,800 repeats, 86,974 ordered rows and 113,372 Python
assertions/pass. Model independence remains bounded by the shared native
primitives and serializers, as recorded in the unchanged MODEL-REVIEW.

All 57 retained adapters freshly match 109,808 native/Rust cases. Measured
map: 58 adapters/112,895 cases with unchanged source pins. Workspace fmt,
locked offline all-target check, warnings-denied Clippy, 962 tests and
debug/release builds pass. Scenario fixture timing is 255.013 us native
versus 119.108 us Rust (2.14x), including JSON/observations/bridge; this is
not an application-speed result.

The 7,351-file dirty entry boundary retains 7,343 unchanged files and eight
exact before-images. Cases/generated bindings were sealed before production
edits. Original C++, frozen planning, previous recordings and historical
verifiers retain bytes. No tolerance, known difference, waiver or activation
occurs. Reproduce with ir-nop-unit/verify.py and isolated Python 3.14.6 as
in the checkpoint; phases: workspace, retained, unit, bench, report. Keep
compilation and DLL-loaded checks in separate processes; never reseal old
receipts. The root Cargo.lock is validated by locked offline workspace
checks despite the gate's unit-local lockfile warning.

Stop after this approved unit; no next-unit work has started. General ISA
dispatch, HINT, scoped/block/nested execution, active lifecycle/donor
replacement, suspended aliases, full graph/destructor lifetimes, allocator
exhaustion, solver and LLVM remain separate. Load rust-anything for the
next authorized unit; whole-library migration is incomplete.

The following ADR-110 and older handoffs are historical; ADR-110 approval
and implementation are complete under ADR-111.

ADR-110 completes native NOP/common IR planning (2026-11-25), claim
`codex-ir-nop-plan-2026-11-25` (planning done).
[Concrete plan](ir-nop-plan.md) |
[Research](research/ir-nop-contracts.md) |
[Validation](ir-nop-planning/validation.json) |
[Preservation](ir-nop-planning/AUDIT.md).

Next action is approval of this single implementation unit and its explicit
safe Rust API boundaries. Propose owner process_nop/build_nop_semantics on
InstructionHandle, with real symbolic PC expression/assignment, physical
write and taint, common pre/post IR, and native invalid-type fault 3.
Reject known non-NOP types with the plan's explicit migration-boundary
diagnostic and timing; never silently report success or native FAULT_UD.
Safe borrow conflicts and ADR-099 processing size bounds are documented
Rust boundaries. HINT/scoped/block/nested execution remain separate.

LEA force=true runs before old effects clear. Pre-IR preserves taint/taken/
undefined/other metadata; zero labels can require an additional PC read.
NOP uses canonical PC width, preserves symbolic versus physical odd-PC
differences and clears PC taint. Post-IR has sticky instruction taint and
ONLY_ON_SYMBOLIZED priority. A symbolic replacement root can survive while
the original concrete write effect is removed. Errors retain IDs, owner/
physical-write/attachment progress and callback suppression. Use actual
Context state and short handle borrows; do not clone whole Instructions.

The native matrix checks 2,780 complete direct/decomposed scenarios and ten
further repeats (27,800 comparisons), retaining 86,974 ordered rows and
113,372 Python assertions/pass. Five equivalent transports plus 91 invalid
requests freeze 2,876 future bridge inputs. Python checks have explicit
bounds in MODEL-REVIEW; callback-error/decoder/LEA/graph payloads remain
complete native regression evidence using shared primitives/serializers.

The 7,325-file dirty entry boundary retains 7,322 unchanged files and three
exact document before-images. Fresh retained map-pin checks keep 57 adapters/
109,808 cases without source changes. Production/Cargo, old recordings/
bindings, original C++ and historical evidence are unchanged. Existing Rust
gates/diffs/workspace/benchmarks remain historical ADR-109 results. There is
no new Rust bridge/recording/diff/gate/benchmark/shadow/activation yet.

Reproduce with ir-nop-planning/build.py followed by verify.py using isolated
Python 3.14.6 as in the plan. Phases: native, map, report. Keep compilation
and DLL-loaded verification separate; never reseal old receipts. After
approval, record every frozen input before production edits, implement and
run the plan's exact gate/diff/shadow/binding-free/workspace checks, then stop
at this one unit. Whole-library migration is incomplete; load rust-anything.

The following ADR-109 and older handoffs are historical. ADR-109 remains
complete; this continuation adds planning only.

ADR-109 completes the approved ADR-108 mutable-filter memory disassembly
unit (2026-11-25), claim `codex-filter-disassembly-2026-11-25` (done).

[Checkpoint](filter-disassembly-unit/CHECKPOINT.md) |
[Validation](filter-disassembly-integration/validation.json) |
[Preservation](filter-disassembly-integration/AUDIT.md) |
[Measured map](filter-disassembly-integration/PORT_MAP.md).

Owner/scoped disassemble_with_filter(address, Option<&mut F>) passes the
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

All 3,718 recorded cases match, including all 3,507 frozen inputs. Gate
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

The 7,206-file dirty entry boundary retains 7,199 unchanged in-place files
and seven exact before-images. Cargo adds only the verification package;
production stays binding-free with unchanged dependencies. Frozen planning,
prior cases/generated bindings, original C++, source/dependency pins and
historical verifier boundaries retain bytes. No tolerance, waiver or source
activation occurs. An initial recording under the wrong system Python was
rejected and archived as diagnostics; the accepted isolated-Python recording
was sealed before production edits and remains unchanged.

Use filter-disassembly-unit/verify.py with isolated Python 3.14.6 as in
the checkpoint. Phases are workspace, retained, unit, bench and report.
Keep compilation and DLL-loaded verification separate. Ordinary reproduction
runs fresh build/diff/gate. Native/tool rebuilds need separately audited
artifacts; do not reseal old verifiers or receipts.

Stop at this completed approved unit; no next-unit work has started.
Suspended-vector/same-active-filter aliases, active CPU lifecycle/donor
routing, arbitrary registered-callback opcode/LEA/size edits, full graph/
destructor lifetimes, arbitrary opcodes, ARM execution/IR, solver and LLVM
remain separate. Load rust-anything next; whole-library migration is incomplete.

The following ADR-108 and older notes are historical; ADR-108 approval
and implementation are complete under ADR-109.

ADR-108 completes native mutable-filter memory disassembly planning
(2026-11-25), claim `codex-filter-disassembly-plan-2026-11-25` (planning done).
[Concrete plan](filter-disassembly-plan.md) |
[Primary-source research](research/filter-disassembly-contracts.md) |
[Validation](filter-disassembly-planning/validation.json) |
[Preservation](filter-disassembly-planning/AUDIT.md).

Next action is approval of this single implementation unit and its explicit
nullable-filter, double-copy and fallible-capacity boundaries. Propose
owner/scoped disassemble_with_filter(address, Option<&mut F>) with a mutable
FnMut(scoped Context, live Vec<Instruction>) -> Result<bool, String>.
Architecture guards before null-filter rejection; true stops. Append a
decoded copy, advance the independent wrapping cursor, then invoke filter.
Edits/erase/clear/insert affect the vector, never the already advanced cursor.
Branches do not implicitly stop. Final BasicBlock construction copies again
without rebasing. Apply ADR-029 clone(false) at both boundaries; native
copied Thumb is never read. Propose top-level fallible capacity reservation
for working append and final copy, with the documented Rust diagnostic.

Native evidence checks 3,423 complete source-derived compositions and ten
further repeats (34,230 comparisons), retaining 155,597 complete ordered
rows and 341,871 Python assertions/pass. Six equivalent transport variants
and 78 invalid requests freeze 3,507 future bridge inputs. Two calls and
follow-up probes preserve live state, escaping callback errors and retries.
Both native paths share decoder/filter/serializers. Python checks full
vector transitions, cursor/polarity/errors, live memory/PC/mode and sticky
suppression, plus 16/0 outer-fetch callback rows per successful filter.
Captured-byte timing/address rules have extra independent checks for the
control-flow-filter subset; general late/nested/IT payloads remain native
regression evidence. No final row is masked.

The 7,180-file dirty entry boundary retains 7,177 unchanged files and three
exact tracking-document before-images. A fresh retained map-pin check keeps
56 adapters/106,090 cases with no source-pin changes. Production/Cargo,
prior cases/generated bindings, original C++ and historical verifiers retain
bytes. Previous Rust diffs/gates/workspace/benchmarks remain historical
ADR-107 evidence. No new Rust bridge/recording/diff/gate/bench/shadow or
source activation occurs in this planning checkpoint.

Reproduce with filter-disassembly-planning/build.py, then verify.py, using
isolated Python 3.14.6 as in the plan. Phases are native, map and report.
Keep compilation and DLL-loaded verification separate; do not reseal old
receipts. After approval, record all frozen inputs before production edits,
run exact diff/gate/shadow and meaningful binding-free tests, then stop at
this one unit. Suspended-vector/same-filter alias recursion, active lifecycle/
donor replacement, arbitrary callback opcode/LEA/size edits, full graph/
destructor lifetimes, arbitrary opcodes, ARM execution/IR, solver and LLVM
remain separate. Load rust-anything next; whole-library migration is incomplete.

The following ADR-107 and older notes are historical.


ADR-107 completes the approved ADR-106 memory disassembly through control
flow unit (2026-11-25), claim
`codex-control-flow-disassembly-2026-11-25` (done).

[Checkpoint](control-flow-disassembly-unit/CHECKPOINT.md) |
[Validation](control-flow-disassembly-integration/validation.json) |
[Preservation](control-flow-disassembly-integration/AUDIT.md) |
[Measured map](control-flow-disassembly-integration/PORT_MAP.md).

Owner/scoped disassemble_until_control_flow(u64) returns a BasicBlock after
including the first control-flow instruction. Guard architecture before
undefined starts, fetch all sixteen bytes, decode using the actual CPU,
append cloned values without label rebasing and advance the original wrapping
u64 cursor. Do not derive it from PC-fallback labels or use BasicBlock::add.
Errors return no partial block but retain Context/memory/callback/IT state;
successful stop also retains pending IT. No instruction executes or target
is followed. Native copied Thumb is never read; Rust uses ADR-029 false.
Fallible one-slot growth follows decode and precedes append, with the
approved Rust capacity error, no hard cap and no native exhaustion claim.

All 4,590 recorded cases match, including all 4,379 frozen inputs. Gate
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

The 7,063-file dirty entry boundary retains 7,056 unchanged in-place files
and seven exact before-images. Cargo adds only the verification package;
production stays binding-free with unchanged dependencies. Frozen planning,
prior cases/generated bindings, original C++, source/dependency pins and
historical verifier boundaries retain bytes. No tolerance, waiver or source
activation occurs.

Use control-flow-disassembly-unit/verify.py with isolated Python 3.14.6 as
in the checkpoint. Phases are workspace, retained, unit, bench and report.
Keep compilation and DLL-loaded verification separate. The first completed
unit proof reused actual passing diff/gate output with compiled-source
fingerprints; ordinary reproduction runs fresh build/diff/gate. Native/tool
rebuilds require separately audited artifacts. Do not reseal old verifiers.

Stop at this completed approved unit; no next-unit work has started.
The mutable memory-filter overload needs a separate native plan. Suspended
result/current-instruction alias mutation, active lifecycle/donor routing,
custom callback opcode/LEA/size edits, full graph/destructor lifetimes,
arbitrary opcodes, ARM execution/IR, solver and LLVM remain separate.
Load rust-anything next; whole-library migration remains incomplete.

The following ADR-106 and older notes are historical; ADR-106 approval
and implementation are complete under ADR-107.

ADR-106 completes native memory disassembly stopping after control flow
planning (2026-11-25), claim
`codex-control-flow-disassembly-plan-2026-11-25` (planning done).
[Concrete plan](control-flow-disassembly-plan.md) |
[Primary-source research](research/control-flow-disassembly-contracts.md) |
[Validation](control-flow-disassembly-planning/validation.json) |
[Preservation](control-flow-disassembly-planning/AUDIT.md).

Next action is approval of this one concrete implementation unit and its
explicit safe copy/capacity boundaries. Propose documented owning/scoped
disassemble_until_control_flow(u64) -> Result<BasicBlock, String> in the
existing binding-free Context. Use actual CPU, captured-address byte reads,
incremental single-instruction decoding and direct BasicBlock live-vector
clone appends. Guard architecture before undefined starts, fetch all sixteen
bytes, include the control-flow instruction and stop without a later fetch.
Control flow is broader than branch; never execute/follow the target.

Do not use BasicBlock::add: it rebases supplied labels and breaks cursor
zero's PC fallback. Advance the local wrapping u64 memory cursor by decoded
size independently of each labeled address. Errors return no partial block
but retain memory/PC/mode, sticky callback suppression, nested state and IT.
Successful control-flow stop also retains remaining pending IT. Native copied
Thumb is undefined and never observed; Rust return copies follow ADR-029
false. Proposed try_reserve(1) after decode, before append, has a documented
Rust capacity diagnostic, no hard count cap and no native exhaustion claim.

Native evidence checks 4,306 complete source-derived single-decoder
compositions and ten further repeats (43,060 comparisons), retaining
215,104 complete rows and 436,777 explicit Python assertions/pass. Two
calls and follow-up probes per fixture preserve retry/IT observations.
Six equivalent transport variants and 67 invalid requests freeze 4,379
future bridge inputs. Both native paths share the decoder; decoded fields,
late failures and hidden IT are regression data, not an independent decoder.

The 7,037-file dirty entry boundary retains 7,034 unchanged files and three
exact document before-images. Fresh retained map-pin checks preserve 55
adapters/101,500 cases using ADR-105 mirrors. Production/Cargo bytes, prior
cases/bindings, original C++ and historical verifier boundaries are unchanged.
Earlier Rust gates/diffs/workspace checks/benchmarks remain historical.
No new Rust bridge/recording/diff/gate/benchmark/shadow or activation occurs.

Reproduce with control-flow-disassembly-planning/build.py, then verify.py,
using isolated Python 3.14.6 as in the plan. Phases: native, map, report.
Keep builds and DLL-loaded verification in separate processes; never reseal
old receipts. After approval, record all frozen inputs before production
edits, follow exact gate/diff/shadow and meaningful binding-free tests, then
stop at this one unit. Mutable filters, active lifecycle/donor routing,
custom callback opcode/LEA/size edits, full graph/destructor lifetimes, ARM
execution/IR, solver and LLVM remain later work. Load rust-anything next;
whole-library migration is incomplete.

The following ADR-105 and older checkpoint notes are historical.

ADR-105 completes the approved ADR-104 Context in-place BasicBlock
disassembly implementation (2026-11-25), claim
`codex-block-disassembly-2026-11-25` (done).
[Behavior/reproduction](block-disassembly-unit/CHECKPOINT.md) |
[Validation](block-disassembly-integration/validation.json) |
[Preservation](block-disassembly-integration/AUDIT.md) |
[Measured map](block-disassembly-integration/PORT_MAP.md).

ArmContext and CallbackContext expose disassemble_block(&mut BasicBlock,
u64), using live slots and the actual CPU. Guard architecture even for an
empty block; assign each local cursor before decoding, then wrapping-add
decoded size to that cursor. Do not use next_address for advancement: zero
PC fallback changes only the current label. Errors retain prefix/current
writes, untouched suffixes, callback suppression, physical PC/mode and IT.
Branches/returns continue; this overload never fetches opcode memory.

Existing slot Thumb, opcode tails and graph/effect owners are preserved.
Native observed Thumb is explicitly initialized after vector growth; copied
uninitialized flags are never read. Rust copied-false policy does not reset
live values. The existing safe size guard is per visited element, after its
cursor assignment; prevalidating all elements changes mutation order.
Same suspended block/element alias mutation, active lifecycle/donor routing
and custom callback opcode/LEA/size edits remain outside this unit.

All 1,688 recorded cases match, including 1,477 frozen inputs. Gate 12/12,
four clean shadows, 16 binding-free tests, two bridge tests and 24 extra
transport traps pass. The unchanged native matrix repeats 1,383 scenarios
ten times (13,830 comparisons), retaining 36,213 complete ordered rows and
101,766 source-derived checks/pass. Both native compositions share the CPU
decoder; decoded fields, late failures and hidden IT remain regression data.

All 54 retained adapters freshly match 99,812 native/Rust cases. The measured
map has 55 adapters/101,500 cases and unchanged recording pins. Workspace
fmt, locked offline all-target check, warnings-denied Clippy, 894 tests and
debug/release builds pass. Isolated scenario timing is 686.954 us native
versus 582.097 us Rust (1.18x), including setup/JSON/observations/bridge;
no direct API or application-speed improvement is inferred.

The 6,922-file entry dirty boundary is retained through 6,915 unchanged
files and seven exact before-images. Cargo adds only the verification
package; production dependencies remain unchanged and binding-free.
Frozen planning, prior cases/generated bindings, source/dependency pins,
original C++ and historical verifier boundaries retain bytes. No tolerance,
waiver or activation occurs.

Use block-disassembly-unit/verify.py with isolated Python 3.14.6 as in the
checkpoint. Keep compilation and DLL-loaded verification separate. The
first cached tool proof uses actual captured results with compiled-source
fingerprints; ordinary reproduction runs fresh build/diff/gate. Native
toolchain/observer rebuilds require separately audited artifacts.

Stop at this completed approved unit. No next-unit work has started.
Next proposed work is a separate plan for memory disassembly stopping after
control flow, followed later by mutable filters. Full graph/destructor
lifetimes, active lifecycle/donor routing, ARM execution/IR, solver and LLVM
remain separate. Load rust-anything next; whole-library migration is incomplete.

The following ADR-104 planning notes are historical; approval and
implementation are complete under ADR-105.

ADR-104 completes native Context in-place BasicBlock disassembly planning
(2026-11-25), claim `codex-block-disassembly-plan-2026-11-25`
(planning done). [Concrete plan](block-disassembly-plan.md) |
[Primary-source contracts](research/block-disassembly-contracts.md) |
[Validation](block-disassembly-planning/validation.json) |
[Preservation](block-disassembly-planning/AUDIT.md).

Next action is approval of this one concrete implementation unit and its
explicit boundaries before bridge/record/production edits. Propose owning
and scoped disassemble_block(&mut BasicBlock, u64) in the existing
binding-free Context, using live Instructions and the actual CPU.
Do not derive the cursor from next_address: PC fallback changes only the
instruction label. Assign caller cursor, decode, then wrapping-add decoded
size to the original cursor. Empty configured blocks succeed, unconfigured
blocks fail before mutation, and errors retain partial writes and CPU state.

Keep existing slot Thumb, effect/root identities, callback suppression,
scoped reentry and IT progression. The native observer initializes each
slot after vector growth and reads no copied native uninitialized Thumb.
Existing safe oversized-metadata rejection must occur per visited element
after assigning its cursor; whole-block prevalidation would change ordering.
Same suspended block/element alias mutation, active lifecycle/donor routing
and custom opcode/LEA/size callback edits remain outside the bounded unit.

Native evidence: 1,383 scenarios equal complete source-derived compositions
of native single-instruction decoding; ten further repeats yield 13,830
exact comparisons. One pass retains 36,213 complete ordered rows and
101,766 explicit Python source-derived checks. Six equivalent variants and
88 invalid requests freeze 1,477 future bridge inputs. Complete decoded
metadata, late failures and hidden IT remain native regression data; the
composition shares the native decoder. No independent decoder is claimed.

The 6,897-file entry dirty boundary is retained through 6,894 unchanged
files and three document before-images. A fresh recording-pin map check
retains 54 adapters/99,812 cases with no upstream change. Previous Rust
diff/gate/workspace/benchmark results remain historical ADR-103 evidence.
No production Rust/Cargo edit, new bridge, rust-anything recording, Rust
diff/gate/benchmark/shadow or activation occurs in this planning checkpoint.

Reproduce with block-disassembly-planning/build.py then verify.py using
isolated Python 3.14.6 as in the plan; phases are native, map and report.
Keep builds and DLL-loaded phases separate and do not reseal old verifiers.
Load rust-anything next. Await approval before implementing this unit.
Memory filter/control-flow-stop overloads, full graph/destructor lifetimes,
ARM execution/IR, solver and LLVM remain later work. Whole-library migration
is incomplete.

The following ADR-103 and older checkpoint notes are historical.

ADR-103 completes the approved ADR-102 standalone BasicBlock implementation
(2026-11-24), claim `codex-basic-block-2026-11-24` (done).
[Behavior/reproduction](basic-block-unit/CHECKPOINT.md) |
[Validation](basic-block-integration/validation.json) |
[Preservation](basic-block-integration/AUDIT.md) |
[Measured map](basic-block-integration/PORT_MAP.md).

The shared binding-free BasicBlock copies verified Instruction values and
shares their AST/expression owners. Constructor/add address rules, full-u32
size metadata, u64 wrapping, erase without rebasing, exact empty endpoint
errors and printing match the compared contract. Overlap assignment and
erase use Instruction::assign_from to preserve initialized slot Thumb;
do not replace typed remove with Vec::remove. New copies safely initialize
Thumb false. Native copied Thumb is uninitialized and never read. External
instructions_mut Vec edits use the approved Rust move/allocation boundary.

All 1,431 recorded cases match, including all 1,220 frozen inputs. Gate
passes 12/12; four shadow modes have zero mismatches. Twelve binding-free
tests, two bridge tests and 24 additional transport traps pass. The unchanged
native matrix repeats 1,146 scenarios ten times (11,460 comparisons), with
17,766 complete defined rows and 59,022 source-derived checks/pass. Seed
operand/effect payloads remain native regression data; the independent model
does not reimplement arbitrary graphs. Full defined final rows remain exact.

All 53 retained adapters freshly match 98,381 native/Rust cases. The measured
map has 54 adapters/99,812 cases, preserving source-hash receipts. Workspace
fmt, locked offline all-target check, warnings-denied Clippy, 876 tests and
debug/release builds pass. Final isolated scenario benchmark is 848.112 us
native versus 724.562 us Rust (1.17x), with fixture setup, JSON, observations
and bridge included. No direct API or application speed is inferred.

The initial 6,785-file dirty boundary is preserved through 6,778 unchanged
files and seven exact before-images. A separate documentation extension
archives the skill-required BasicBlock glossary mapping without replacing
the six-file entry allowlist. Cargo adds only the verification package;
production dependencies remain unchanged and binding-free. Frozen planning,
prior cases/generated bindings, original/source/dependency pins and old
verifier boundaries remain. No waiver, tolerance or source activation occurs.

Use basic-block-unit/verify.py with isolated Python 3.14.6 as in the
checkpoint; keep compilation and DLL-loaded verification separate. The
initial cached tool proof is source-fingerprint bound; ordinary reproduction
runs fresh build/diff/gate. Native observer/toolchain changes require a
separately audited artifact. The gate scans the catching adapter; exact
native endpoint errors are also covered by direct tests and frozen cases.

Stop at this completed approved unit. No next-unit work has started.
Next proposed work is a separate plan for Context in-place BasicBlock
disassembly, followed later by memory filter/control-flow-stop overloads.
Full graph/destructor lifetimes, active lifecycle/donor routing, custom
callback LEA/size edits, ARM execution/IR, solver and LLVM remain separate.
Load rust-anything next; whole-library migration remains incomplete.

The following ADR-102 planning notes are historical; its concrete plan and
safe boundaries were approved and implemented under ADR-103.

ADR-102 completes standalone BasicBlock value-container native planning
(2026-11-24), claim `codex-basic-block-plan-2026-11-24` (planning done).
[Concrete plan](basic-block-plan.md) |
[Primary-source research](research/basic-block-contracts.md) |
[Validation](basic-block-planning/validation.json) |
[Preservation](basic-block-planning/AUDIT.md).

No implementation approval has been received. The next action is user
approval of this concrete unit and its explicit Thumb/raw-Vec boundaries,
then a single BasicBlock implementation checkpoint. Context block/filter/
control-flow-stop decoding is later work. Load rust-anything next.

The proposed production type lives with verified Instruction in the shared
binding-free foundation. It distinguishes vector construction from add,
preserves existing addresses on remove, wraps u64 next addresses, accepts
full-u32 size metadata without decoding, returns exact empty endpoint errors
and shares anchored graph handles while copying value payloads. Assignment
and erase must call Instruction::assign_from on retained slots so initialized
destination Thumb survives. New copies use ADR-029 false; native copied
Thumb is uninitialized and never read. External mutations through raw Vec
follow Rust move semantics, explicitly outside C++ vector Thumb/capacity
parity. Do not silently substitute Vec::remove for the block's own remove.

Native evidence: 1,146 scenarios, ten repeats (11,460 exact comparisons),
17,766 complete defined rows and 59,022 source-derived checks/pass. Six JSON
variants and 68 invalid requests freeze 1,220 future bridge inputs. The
independent model derives container transitions; native seed operand/effect
payloads remain regression inputs. Only explicitly initialized, non-reallocated
slots have their native Thumb queried. There is no arbitrary graph-lifetime,
block decoding, allocator-exhaustion or application-speed claim.

All 6,758 initial files retain their boundary: 6,755 remain identical in
place; the three tracking documents retain exact before-images. Existing
dirty ADR-101 production/Cargo changes are preserved. A fresh map pin check
retains 53 adapters/98,381 cases using ADR-101 mirrors; last diffs/workspace
tests are historical. No production/Cargo edits, Rust bridge, new diff/gate/
benchmark/shadow or activation is included. Prior verifiers are not resealed.

Reproduce with isolated Python 3.14.6 through basic-block-planning/build.py,
then verify.py (native, map, report phases), as documented in the plan.
Keep compilation and DLL-loaded phases separate. Implementation must record
the frozen inputs before production edits, preserve all existing evidence,
add binding-free Thumb/alias tests, pass exact diff/gate and stop at this
unit. Whole-library migration remains incomplete.

The following notes describe completed ADR-101 and older checkpoints.

ADR-101 completes the approved ADR-100 Context count-bounded memory
disassembly implementation (2026-11-24), claim
`codex-memory-disassembly-2026-11-24` (done).
[Behavior/reproduction](memory-disassembly-unit/CHECKPOINT.md) |
[Validation](memory-disassembly-integration/validation.json) |
[Preservation](memory-disassembly-integration/AUDIT.md) |
[Measured map](memory-disassembly-integration/PORT_MAP.md).

ArmContext and CallbackContext now expose disassemble_memory(address, count).
The implementation reuses the current CPU and captured-address byte reads,
preserving count/defined-start ordering, all 16 fetches, wrapping addresses,
PC-label versus memory-cursor separation, mid-fetch writes, nested entry,
sticky suppression and IT state after errors. A minimal scoped clear_memory
delegate supports the native callback-clear cases. One ARM32 match arm
preserves native AL inversion; nineteen frozen failures now match.

All 3,773 new cases match, including 3,562 frozen planning inputs. Gate 12/12,
four clean shadow modes, 15 binding-free tests, four adapter tests and 24
additional transport traps pass. The frozen native matrix retains 34,680
repeat comparisons, 84,841 complete ordered rows and 684,115 source-derived
checks/pass; full decoded fields and hidden IT remain native regressions.
All 52 retained adapters freshly match 94,608 cases; the measured map has
53 adapters/98,381 cases. Workspace fmt/check/Clippy, 862 tests and debug/
release builds pass. Native/Rust scenario timing is 201.785/111.605 us,
1.81x with fixture setup, JSON, observations and bridge included; this does
not establish direct API or application speed.

Native copied Instruction Thumb remains unqueried because it is
uninitialized; Rust follows ADR-029 clone(false), checked directly.
try_reserve_exact follows architecture validation and returns the approved
Rust capacity diagnostic. There is no hard count cap, native allocator
message equivalence or exhaustion probe. Existing Capstone remains a
partial fit (Rust 5.0.6 versus native 5.0.7).

The initial 6,648-file dirty boundary is preserved through 6,641 unchanged
files and seven exact before-images. Cargo adds only the new verification
package. Frozen planning, historical verifiers, prior recordings/generated
bindings, original C++ and source/dependency pins retain their boundaries.

Stop at this completed unit. No original-source activation or next-unit
work has started. BasicBlock/filter/control-flow-stop overloads, custom
callback LEA/size edits, arbitrary metadata/opcodes, lifecycle/donor routing,
full graph/destructor lifetimes, ARM execution/IR, solver and LLVM remain
separate. Reproduce using memory-disassembly-unit/verify.py with isolated
Python 3.14.6; keep compilation and DLL-loaded phases separate. Load
rust-anything next; whole-library migration remains incomplete.

The following ADR-100 planning notes are historical; approval and
implementation are complete under ADR-101.

ADR-100 completes native Context count-bounded memory disassembly planning
(2026-11-24), claim `codex-memory-disassembly-plan-2026-11-24` (planning done).
[Concrete plan](memory-disassembly-plan.md) |
[Research](research/memory-disassembly-contracts.md) |
[Validation](memory-disassembly-planning/validation.json) |
[Measured retained map](memory-disassembly-planning/PORT_MAP.md).

Next action: obtain approval of this one concrete implementation unit,
including the explicit safe native-copy and capacity boundaries. Proposed
owner/scoped disassemble_memory(address, count) uses existing in-place
CPU decoding and captured-address byte reads; no BasicBlock is required.
Do not use generic read_memory_area blindly: callback edits to temporary
MemoryAccess must not redirect the physical byte lookup. Advance the
loop cursor from its original value, independently of PC fallback labels.

Native result copy omits Thumb initialization, so the observer never reads
returned Instruction Thumb. Rust should use existing ADR-029 clone(false),
with a separate direct test and no native parity claim for that field.
Use try_reserve_exact after the architecture guard and the plan's Rust
boundary error. Do not cap count or probe native memory exhaustion.

There are 3,468 native scenarios, ten exact repeats (34,680 comparisons),
84,841 ordered rows and 684,115 explicit invariant checks/pass. Two calls
per scenario exercise retry, suppression and IT persistence. Full decoded
IDs/text/operands, late errors and IT progression remain unprojected native
regression evidence; some cursor checks use successful decoded sizes.
Six valid variants and 88 invalid requests freeze 3,562 future bridge inputs.

All 52 retained adapters freshly match 94,608 native/Rust cases; the measured
map preserves recording source pins. Workspace fmt/check/Clippy, 843 tests
and debug/release builds pass with the unchanged lockfile. The initial
6,563 tracked files are preserved through 6,560 unchanged files and three
exact before-images. Historical verifiers retain their own boundaries.

Use memory-disassembly-planning/build.py then verify.py with isolated Python
3.14.6 as in the plan. Phases: native, workspace, retained, map, report.
Keep builds and DLL-loaded phases separate. This is native planning only:
no new Rust bridge, diff, gate, benchmark, shadow or source activation is
claimed. Custom callback LEA/size edits, BasicBlock/filter decoding, arbitrary
opcodes/metadata, active lifecycle/donor replacement, full graph lifetimes,
ARM execution/IR, solver and LLVM remain separate. Load rust-anything next;
whole-library migration remains incomplete.

The following notes describe completed ADR-099 and earlier checkpoints.

ADR-099 completes the approved ADR-098 Context single-instruction disassembly
implementation (2026-11-24), claim `codex-context-disassembly-2026-11-24` (done).
[Behavior/reproduction](context-disassembly-unit/CHECKPOINT.md) |
[Validation](context-disassembly-integration/validation.json) |
[Preservation](context-disassembly-integration/AUDIT.md) |
[Measured map](context-disassembly-integration/PORT_MAP.md).

ArmContext and CallbackContext now expose disassemble(&mut Instruction).
Shared std-only events carry incremental writes from the existing CPU
converters, preserving early guards, PC fallback/callback suppression,
selected/live ARM32 Thumb, IT state, partial error mutations, opcode tail,
AArch64 stored Thumb, sticky flags and retained effect/expression/root
identities. Oversized metadata is safely rejected before buffer access or
operand clearing. Production dependencies remain unchanged.

All 2,805 new recorded cases match; gate 12/12, four clean shadows, twelve
binding-free tests, four adapter tests and 24 additional JSON traps pass.
The unchanged 2,500 native scenarios repeat ten times with 27,426 complete
rows and 306,134 source-derived checks/pass. Decoded metadata, late errors
and IT progression remain complete unprojected native regressions outside
the invariant model. Two supplemental native error snapshots match full
Rust output and repeat ten times, separately from the generated corpus.

All 51 retained adapters freshly match 91,803 native/Rust cases. The measured
map has 52 adapters/94,608 cases with unchanged source pins. Workspace fmt,
locked offline check, warnings-denied Clippy, 843 tests and debug/release
builds pass. Timings include fixture/JSON/observations/bridge costs and do
not establish direct-method or application speed.
Scenario timing: 329.147 us native versus 267.777 us Rust (1.23x), ship verdict.

The 6,433-file initial dirty boundary is preserved through 6,423 unchanged
files and ten exact before-images. Cargo adds only this verification package.
Frozen planning, earlier recordings/generated bindings, source pins and
historical verifiers retain their bytes and original boundaries. Runtime
.rust-anything cache entries are explicitly separated from immutable bindings
in the new audit receipt; no binding or case hash changes.

Use context-disassembly-unit/verify.py with isolated Python 3.14.6 as in
CHECKPOINT.md. Phases: workspace, retained, unit, bench, report. Keep builds
and DLL-loaded phases separate; do not reseal historical verifiers. Stop
after this completed approved unit. No original-source activation or next
unit has started. Memory/block decoding, alias mutation of the suspended
instruction, active lifecycle/donor replacement, arbitrary metadata/opcodes,
full graph/destructor lifetimes, ARM execution/IR, solver and LLVM remain
separate. Load rust-anything next; whole-library migration is incomplete.

The following notes describe the completed ADR-098 planning checkpoint.

ADR-098 completes native Context single-instruction disassembly planning
(2026-11-24), claim `codex-context-disassembly-plan-2026-11-24` (planning done).
[Concrete plan](context-disassembly-plan.md) |
[Primary-source contracts](research/context-disassembly-contracts.md) |
[Validation](context-disassembly-planning/validation.json) |
[Measured retained map](context-disassembly-planning/PORT_MAP.md).

Propose owning/scoped in-place disassemble methods, using the actual CPU and
existing conversion algorithms through std-only incremental typed updates.
Preserve failure-time mutations, PC fallback/callback suppression, saved
ARM32 decoder selection versus live Thumb, IT state, opcode tail, sticky
flags and retained effects/expression roots. Guard oversized opcode metadata
at the safe Rust boundary without probing native out-of-bounds reads.
No new external production crate, unsafe code, source activation or execution.

The 2,500 native scenarios repeat ten times, retaining 27,426 complete ordered
rows and performing 306,134 source-derived checks/pass. Complete decoded
IDs/text/operands, late-error partial metadata and hidden IT progression are
unprojected native regression observations outside the independent model.
Six valid transport variants and 88 malformed inputs freeze 2,594 future
bridge cases. Actual scoped Rust entry tests follow only after approval.

All 51 retained adapters freshly match 91,803 native/Rust cases; recording
source pins are unchanged. Workspace fmt, locked offline all-target check,
warnings-denied Clippy, 827 tests and debug/release builds pass. The 6,349
initial files retain their boundary through 6,346 unchanged files and three
exact documentation before-images. Production/Cargo, historical evidence,
recordings and generated code retain their bytes. No new Rust bridge, diff,
gate, benchmark, shadow or activation is claimed.

Use context-disassembly-planning/build.py then verify.py with isolated Python
3.14.6 as in the plan. Phases: native, workspace, retained, map, report. Keep
compilation separate from DLL-loaded phases. Historical verifiers retain
their own boundaries and must not be resealed. Await approval of this concrete
unit before bridge/recording/production edits. Memory/block disassembly,
active lifecycle/donor routing, mutation of the suspended instruction through
callback aliases, ARM execution/IR, solver and LLVM remain separate. Load
rust-anything next; the whole-library migration remains incomplete.

The following notes describe completed ADR-097 and earlier checkpoints.

Current checkpoint: ADR-097 implements the approved ADR-096 LEA base/index
CPU-validity unit; claim `codex-lea-register-validity-2026-11-24` is done.
[Behavior/reproduction](lea-register-validity-unit/CHECKPOINT.md) |
[Validation](lea-register-validity-integration/validation.json) |
[Preservation](lea-register-validity-integration/AUDIT.md) |
[Measured map](lea-register-validity-integration/PORT_MAP.md).

The shared builder now uses CPU-valid base/index IDs for width and reads.
LeaRegisterValidity carries named base/index/segment flags from metadata-only
lookup at both callers. Foreign/INVALID fields skip readers and use actual
zero nodes. Preserve PC width priority, subtraction-of-zero structure,
one-bit default displacement, segments, current symbolic roots, staged
callbacks, force/publication and sticky failure/retry. Direct low-level
helper users must adapt; ordinary entry-point signatures stay intact.

All 3,064 new cases match; gate 12/12, four clean shadows, nine binding-free
and three bridge tests pass. The unchanged 2,724 native scenarios repeat ten
times and retain 25,054 complete ordered rows with 212,482 source-derived
fields/pass. SMT/hash/depth remain unprojected native regression observations
outside that numeric model. Twenty-four additional JSON traps match.
All 50 retained adapters freshly match 88,739 native/Rust cases; the measured
map has 51 adapters/91,803 cases with unchanged source pins. Workspace checks,
827 tests and debug/release builds pass. Scenario timing: 346.775 us native versus 38.467 us Rust (9.01x).
This includes JSON/setup/observations/bridge, with no direct-method or
application speed claim. The checkpoint explains guarded snapshots,
finite variable anchoring and the unmeasured zero-width/GPR fallback.

The 6,242-file initial boundary is preserved through 6,235 unchanged files
and seven exact before-images. Cargo adds only this verification package.
Production dependencies and historical evidence retain their bytes and
boundaries; do not reseal old verifiers. The new shadow verifier uses the
exact generated RUST_ANYTHING_UNIT_FERRITON_LEA_REGISTER_VALIDITY name.

Use lea-register-validity-unit/verify.py with isolated Python 3.14.6 as in
CHECKPOINT.md. Phases: workspace, retained, unit, bench, report. Keep builds
and DLL-loaded phases separate. Stop after this completed approved unit.
No source activation or next-unit work. Arbitrary metadata/decorations/modes,
active lifecycle replacement, donor callback routing, BasicBlock, ARM
execution/IR, solver and LLVM remain separate. Load rust-anything next.
The whole-library migration remains incomplete.

The following notes describe the completed ADR-096 planning checkpoint.


Current checkpoint: ADR-096 native LEA base/index CPU-validity planning is
complete, claim `codex-lea-register-validity-plan-2026-11-24` (planning done).
Read [the concrete plan](lea-register-validity-plan.md), then
[the source contracts](research/lea-register-validity-contracts.md).
[Validation](lea-register-validity-planning/validation.json) |
[Measured retained map](lea-register-validity-planning/PORT_MAP.md).

Await approval of one unit: a named validity value replacing the shared
reader's segment-only flag, metadata validity at both callers and base/index
width/read decisions. Preserve default one-bit displacement, PC-relative
width priority, subtraction-of-zero AST structure, segments, symbolic roots,
force/publication and callback failure/retry. No production edit or new
bridge has started. The source's zero-width/GPR fallback is unmeasured.

The 2,724 native scenarios repeat ten times and check 25,054 complete rows
and 212,482 source-derived fields/pass. Complete SMT/hash/depth remain native
regression observations outside the numeric model. Six valid transport
variants and 123 malformed requests freeze 2,853 future bridge inputs.
The plan explains explicit variable-node ownership and guarded snapshots.

All 50 retained adapters freshly match 88,739 native/Rust cases; source pins
are unchanged. Workspace checks, 815 tests and debug/release builds pass.
The 6,159-file initial boundary is preserved through 6,156 unchanged files
and three exact documentation before-images. Production/Cargo/recordings/
generated files and historical evidence retain their bytes. No new Rust
gate, diff, benchmark, shadow or activation is claimed.

Reproduce with lea-register-validity-planning/build.py then verify.py using
isolated Python 3.14.6 as in the plan. Phases: native, workspace, retained,
map, report. Keep compilation and DLL-loaded replay separate. Historical
verifiers retain their own boundaries and must not be resealed. Active
lifecycle replacement, donor routing, BasicBlock, arbitrary metadata and
modes/decorations, ARM execution/IR, solver and LLVM remain separate. Load
rust-anything next. The whole-library migration remains incomplete.

The following notes describe the completed ADR-095 checkpoint.


Current checkpoint: ADR-095 implements the approved ADR-094 LEA segment
unit; claim `codex-lea-segment-2026-11-24` is done.
[Behavior/reproduction](lea-segment-unit/CHECKPOINT.md) |
[Validation](lea-segment-integration/validation.json) |
[Preservation](lea-segment-integration/AUDIT.md) |
[Measured map](lea-segment-integration/PORT_MAP.md).

The shared builder now adds a CPU-valid segment through the existing reader
and SX factory. Preserve unsigned width wrap and actual node structure,
staged callbacks, force/publication and sticky failure/retry. The explicit
validity input changes the public reader-helper signature; both existing
callers are adapted. Other metadata-validity boundaries remain unchanged.

All 2,573 new cases match; gate 12/12 and four clean shadows pass. Ten
binding-free and three bridge tests pass. All 49 retained adapters freshly
match 86,166 native/Rust cases. Workspace checks, 815 tests and debug/release
builds pass. Scenario timing is 231.749 us native versus 39.671 us Rust
(5.84x), including JSON/setup/observations/bridge costs. No direct-method or
application speed claim. The checkpoint explains the finite variable anchor
and independent numeric-model versus frozen SMT/hash/depth proof boundaries.

Use lea-segment-unit/verify.py with isolated Python 3.14.6 as in CHECKPOINT.md.
Phases: workspace, retained, unit, bench, report. Keep builds and DLL-loaded
phases separate. Initial files and historical verifiers retain their own
boundaries; do not reseal older evidence. Stop after this completed unit.
No source activation or next unit. Broader metadata/decorations/modes,
active lifecycle replacement, donor callback routing, BasicBlock, ARM
execution/IR, solver and LLVM remain separate. Load rust-anything next.

The following notes describe the completed ADR-094 planning checkpoint.

Current checkpoint: ADR-094 native LEA segment planning is complete, claim
`codex-lea-segment-plan-2026-11-24` (planning done). Read
[the concrete next-unit plan](lea-segment-plan.md), then
[the source contracts](research/lea-segment-contracts.md).
[Validation](lea-segment-planning/validation.json) |
[Measured retained map](lea-segment-planning/PORT_MAP.md).

Await approval of the single valid-segment implementation before bridge,
recording or production edits. Preserve unsigned SX wrap and actual AST
structure; the native fixture's variable anchor and independent numeric
model boundaries are explicit in the plan. No new Rust gate or speed claim.

Reproduce with lea-segment-planning/build.py then verify.py using isolated
Python 3.14.6 as in the plan. Phases: native, workspace, retained, map,
report. Keep builds separate from DLL-loaded phases. Initial files and
historical verifiers retain their boundaries; do not reseal older evidence.
Owning lifecycle stays; active scoped reset/reselection, donor callback
routing, BasicBlock simplification and ARM execution remain separate.
Load rust-anything next. The whole-library migration remains incomplete.

The following notes describe the completed ADR-093 checkpoint.

Current checkpoint: ADR-093 implements the approved ADR-092 scoped Thumb
unit; claim `codex-callback-thumb-2026-11-24` is done.
[Behavior/reproduction](callback-thumb-unit/CHECKPOINT.md) |
[Validation](callback-thumb-integration/validation.json) |
[Preservation](callback-thumb-integration/AUDIT.md) |
[Measured map](callback-thumb-integration/PORT_MAP.md).

CallbackContext::is_thumb and set_thumb delegate to the existing owner and
query the actual flag inside callbacks. ARM32 mutates immediately;
AArch64/unconfigured are false/no-op. Pending odd/even PC writes, sticky
failure/retry and LEA work retain their existing algorithms. A callback can
observe false before a successful odd PC commit makes Thumb true. Every new
trace Thumb field is an actual query; no flag cache or output projection.
ADR-091 and all historical evidence retain their recorded boundaries.

All 1,412 new cases match, including 1,201 frozen inputs; gate 12/12, four
clean shadows, eight binding-free tests and three bridge tests pass. The
unchanged 1,056-scenario native matrix repeats ten times, checking 25,400
complete rows and 212,984 fields/pass. Twenty-four additional JSON traps
match. All 48 retained adapters freshly match 84,754 native/Rust cases; the
map has 49 adapters/86,166 cases with unchanged recording source pins.
Workspace checks, 802 tests and debug/release builds pass. Scenario timing:
199.787 us native versus 56.832 us Rust (3.52x), including setup/JSON/observations/bridge;
no direct Thumb-method, decoder, ARM execution or application speed claim.

The initial 5,862-file boundary is preserved through 5,856 unchanged files
and six exact before-images. Cargo adds only the verification package;
production manifests/old dependencies and all prior evidence retain their
bytes. Historical verifiers retain their own boundaries; do not reseal them.

Use callback-thumb-unit/verify.py with isolated Python 3.14.6 as in its
CHECKPOINT.md. Phases: workspace, retained, unit, bench, report. Keep builds
and DLL-loaded phases separate. Stop after this completed approved unit.
No source activation or next unit. Active lifecycle replacement, donor CPU
routing, decoder/IT expansion, BasicBlock simplification, segment arithmetic,
ARM execution/IR, solver and LLVM remain separate. Load rust-anything next.

The following notes describe frozen ADR-092 planning and earlier checkpoints.

Current checkpoint: ADR-092 native Thumb-state planning is complete, claim
`codex-callback-thumb-plan-2026-11-24`. Read
[the concrete plan](callback-thumb-plan.md), then
[primary-source contracts](research/callback-thumb-contracts.md).
[Validation](callback-thumb-planning/validation.json) |
[Measured map](callback-thumb-planning/PORT_MAP.md).

Propose only CallbackContext::is_thumb and set_thumb delegates plus concise
owning/scoped docs. ARM32 queries/sets the actual flag; AArch64/unconfigured
are false/no-op. Preserve pending odd/even PC writes, committed mutations on
failure, sticky concrete suppression, nested visibility and LEA error order.
Do not reuse ADR-091's cached callback Thumb trace or modify its evidence.
The new matrix directly queries the native flag at callback visits/setters.

The 1,056 scenarios repeat ten times, checking all 25,400 complete ordered
rows and 212,984 row fields/pass. Six valid JSON variants and 139 malformed
inputs freeze 1,201 future bridge cases without projection. All 48 retained
adapters freshly match 84,754 native/Rust cases. Workspace checks, 791 tests
and debug/release builds pass. The 5,781 initial files are preserved through
5,778 unchanged files and three exact documentation before-images. No new
Rust bridge/diff/gate/bench/shadow or activation is claimed.

Use callback-thumb-planning/verify.py with isolated Python 3.14.6 as in the
plan. Phases: native, workspace, retained, map, report. Keep builds separate
from DLL-loaded phases. Historical verifiers retain their own boundaries;
do not reseal them. Wait for approval of this concrete two-method unit before
recording/production edits. Owning lifecycle is already present; active
scoped reset/reselection, donor CPU routing, BasicBlock simplification,
segment arithmetic, ARM execution/IR, solver and LLVM remain separate.
Load rust-anything on continuation.

The following notes describe completed ADR-091 and earlier checkpoints.

Current checkpoint: ADR-091 implements the approved ADR-090 scoped physical
architecture-clear unit; claim `codex-callback-architecture-clear-2026-11-24`
is done. [Behavior and reproduction](callback-architecture-clear-unit/CHECKPOINT.md) |
[Validation](callback-architecture-clear-integration/validation.json) |
[Preservation](callback-architecture-clear-integration/AUDIT.md) |
[Measured map](callback-architecture-clear-integration/PORT_MAP.md).

CallbackContext::clear_architecture delegates to its owner and preserves
engines/callback anchors/suppression. Existing access/LEA/error order remains.
All 809 new cases match, including the 598 projected frozen inputs; gate
12/12, four clean shadows, eight binding-free tests and three bridge tests
pass. The unchanged native matrix repeats 480 scenarios ten times and checks
11,346 complete unprojected rows and 92,184 fields/pass. Twenty-four separate
JSON traps match. Native-only exclusive probes remain unprojected in frozen
evidence; actual standalone CPU tests check tag survival. Scoped Thumb trace
fields cache the last actual owning observation; direct tests check actual
post-dispatch Thumb. No hidden Context tag query is claimed.

All 47 retained adapters freshly match 83,945 native/Rust cases; the map has
48 adapters/84,754 cases with unchanged source pins. Workspace checks, 791
tests and debug/release builds pass. Scenario timing is 170.595 us native
versus 44.234 us Rust (3.86x), including JSON/projection/setup/bridge costs.
It measures neither the direct clear method, ARM execution nor application
speed. The initial 5,671 files are preserved through 5,665 unchanged files
and six exact before-images. Cargo adds only the verification package;
production dependencies and historical evidence retain their bytes.

Use callback-architecture-clear-unit/verify.py with isolated Python 3.14.6
as in CHECKPOINT.md. Phases: workspace, retained, unit, bench, report. Keep
builds and DLL-loaded phases separate. Historical verifiers retain their
original boundaries; do not reseal them. Stop at this completed unit. No
source activation or next unit has started. Reset/reselection, donor CPU
replacement, BasicBlock simplification, segment arithmetic, ARM execution/IR,
solver and LLVM remain separate. Load rust-anything on continuation.

The following notes describe the frozen ADR-090 planning checkpoint.

Current checkpoint: ADR-090 native planning is complete, claim
`codex-callback-architecture-clear-plan-2026-11-24`.
Read [the concrete plan](callback-architecture-clear-plan.md), then
[the source contracts](research/callback-architecture-clear-contracts.md).

The proposed next unit adds only scoped clear_architecture and owning/scoped
documentation. Physical clear preserves CPU/engine owners, callback anchors,
symbolic seeds, modes, taint and suppression. Callback LEA refresh uses the
header default force=true and updates the numeric address as well as its AST.
Reset/reselection and donor CPU-state routing remain separate contracts.

The 480 native scenarios repeat ten times and freeze 598 future bridge
inputs. All 47 retained adapters freshly replay 83,945 native/Rust cases;
workspace checks, 780 tests and release build pass.
[Validation](callback-architecture-clear-planning/validation.json) |
[Measured map](callback-architecture-clear-planning/PORT_MAP.md).
The initial 5,591 files are preserved through 5,588 unchanged files and three
documentation before-images. No new Rust bridge/gate/diff/benchmark or
activation is claimed. Await approval of this one concrete unit.

Use callback-architecture-clear-planning/build.py, then verify.py with
isolated Python 3.14.6 as in the plan. Phases: native, workspace, retained,
map, report. Keep native builds and DLL-loaded checks separate. Existing
recordings, generated files, Cargo and historical evidence retain their bytes;
do not reseal historical verifiers. Load rust-anything on continuation.

The following notes describe the completed ADR-089 implementation checkpoint.

Current checkpoint: ADR-089 is complete for the one approved scoped-clear
unit, claim `codex-callback-clear-2026-11-24`.
[Behavior, proof domains and reproduction](callback-clear-unit/CHECKPOINT.md) |
[Validation](callback-clear-integration/validation.json) |
[Audit](callback-clear-integration/AUDIT.md) |
[Measured map](callback-clear-integration/PORT_MAP.md).

The new scoped method uses the existing owning clear and Rc cursor.
Active clear is the explicitly approved Rust-only extension; idle native
recordings do not establish native active-clear equivalence. The checkpoint
lists the direct tests, retained cases, gate/shadow results and measured
idle-scenario timings. The whole-library migration remains incomplete.

Reproduce with callback-clear-unit/verify.py using the isolated Python
3.14.6 setup in CHECKPOINT.md. Phases: workspace, retained, unit, bench,
report. Keep compilation and DLL-loaded checks separate. Generated files,
recordings, frozen planning and historical verifiers retain their original
boundaries; do not reseal them. Stop after this unit. No source activation
or next-unit work has occurred. Load rust-anything on continuation.

The following notes describe the completed ADR-088 planning checkpoint.

Current checkpoint: ADR-088 native idle-clear planning is complete;
`codex-callback-clear-plan-2026-11-24` is done for planning only.
Start with [the concrete proposal](callback-clear-plan.md), then
[the source contracts](research/callback-clear-contracts.md).

The next action requires approval of that one unit, explicitly including
its Rust-only active-clear policy. No scoped implementation or new bridge
has started. [Validation](callback-clear-planning/validation.json) contains
the fresh workspace checks, retained native/Rust replay and preservation
receipt; [measured map](callback-clear-planning/PORT_MAP.md) gives the current
adapter state. The original whole-library scope is still incomplete.

For reproduction use callback-clear-planning/build.py, then verify.py with
the retained isolated Python 3.14.6 environment, as shown in the plan.
Phases are native, workspace, retained, map and report. Keep compilation
and DLL-loaded verification in separate processes. Frozen evidence rejects
changed bytes; do not reseal historical verifiers or change prior source
pins. The before/ directory retains the exact three documentation images
from the initial dirty boundary. Load the rust-anything skill next.

The following notes describe the completed ADR-087 checkpoint.

ADR-087 implements the approved ADR-086 callback-scoped removal plan,
claim `codex-callback-removal-2026-11-24` (done).
[Checkpoint](callback-removal-unit/CHECKPOINT.md) |
[Validation](callback-removal-integration/validation.json) |
[Preservation audit](callback-removal-integration/AUDIT.md) |
[Measured map](callback-removal-integration/PORT_MAP.md).

Scoped remove_callback delegates to the owning Context. Three live loops
advance using their current Rc identity, retaining a constant-time unchanged-
slot path and searching only after shifts. Preserve earliest duplicate-ID
removal, append/nested visibility, prompt noncurrent capture release,
committed errors and sticky suppression. Memory cursors advance after LEA
refresh. No production dependency, storage or scoped clear change.

All 4,685 recorded cases match, including all 4,263 frozen inputs. Gate
passes 12/12 and four shadow modes have zero mismatches. Eight binding-free
and three bridge tests pass. The unchanged native matrix repeats 4,104
scenarios ten times, checking all 86,873 complete model rows and 431,611
row fields/pass. Twenty-four separate JSON traps also match. Snapshot and
capture-lifetime boundaries are described in the checkpoint.

All 45 retained adapters freshly match 75,760 native/Rust cases. The map
contains 46 adapters and 80,445 cases with unchanged source pins. Workspace
fmt, locked offline all-target checks, warnings-denied Clippy, 768 tests,
debug and release builds pass. Bridge-inclusive scenario timings are
197.730 us native versus 44.414 us Rust (4.45x), and LEA scenario timings
35.492 us versus 8.462 us (4.19x); geometric mean 4.32x, both ship verdicts.
These measure scenario/transport costs, not direct removal or ARM execution.

The initial 5,302-file dirty boundary is preserved through 5,296 unchanged
files and six exact approved before-images. Cargo adds only the verification
package. Frozen plans/recordings, generated files, historical evidence,
source locks, DLLs and the source-aware gate tool retain their bytes.
Use callback-removal-unit/verify.py with isolated Python 3.14.6 as in the
checkpoint. Phases: workspace, retained, unit, bench, report. Do not reseal
historical verifiers; native builds and DLL-loaded checks remain separate.

The approved safe Rust extension ends an affected traversal after successful
callback/LEA completion when its active anchor was erased. It adds no error
and retains normal failure propagation/suppression. There is no native
parity claim for active erasure; exception-after-erasure lifetime variants
remain uncharacterized. Scoped clear, Context lifecycle, CPU replacement,
BasicBlock simplification, segment arithmetic, ARM execution/IR, solver
and LLVM remain separate. Stop after this completed unit. No original
binding is activated and no next unit started. Load rust-anything next.

The following notes describe the frozen ADR-086 planning checkpoint.

ADR-086 completes native planning for callback-scoped removal after ADR-085,
claim `codex-callback-removal-plan-2026-11-24` (planning done).
[Concrete plan](callback-removal-plan.md) |
[Primary-source contracts](research/callback-removal-contracts.md) |
[Validation](callback-removal-planning/validation.json) |
[Measured map](callback-removal-planning/PORT_MAP.md).

Propose a scoped remove_callback delegate and Rc-identity cursor relocation
in the three live traversal loops. Keep Vec/Rc storage and the normal
unchanged-slot fast path. Preserve earliest duplicate-ID removal, immediate
append/nested visibility, committed errors, prompt release of removed
noncurrent captures and sticky suppression. Relocate memory-read cursors
only after LEA refresh. Add no production dependency or scoped clear facade.

The native matrix freezes 4,104 scenarios with ten comparisons each,
checking all 86,873 complete source-derived rows and 431,611 row fields/pass.
Twelve JSON variants and 147 malformed requests yield 4,263 future bridge
inputs across two exports. Includes prior/next/same-active-ID erasure,
missing errors caught/propagated, nested ancestor edits, throws/nulls,
post-unwind owning clear/re-registration and 48 actual operand/LEA cases.
Weak probes measure finite callback-capture ownership, not full AST or
registry lifetimes, destructor order or reentry.

All 45 retained adapters freshly match 75,760 native/Rust cases. Workspace
fmt, locked offline all-target check, warnings-denied Clippy, 757 tests and
release build pass. The initial 5,224-file dirty boundary is preserved:
5,221 files remain unchanged and three documentation files have exact
before-images. Production, Cargo, prior plans, recordings, generated
bindings/shadows and historical evidence retain their bytes. All source
pins, researched native sources, DLLs and source-aware gate tool are checked.

Use callback-removal-planning/build.py then verify.py with isolated Python
3.14.6 as in the plan. Phases: native, workspace, retained, map, report.
Keep builds and DLL-loaded phases separate; do not reseal old verifiers.

Stop for approval before bridge generation or production implementation.
The concrete plan explicitly proposes a safe Rust extension for erased
active anchors: finish the affected traversal after successful callback/LEA
completion, without a new error; no native parity is claimed for that path.
Normal-return active native erasure invalidates its iterator. Exception-
after-erasure lifetime variants remain uncharacterized rather than all
being declared undefined. Scoped clear, Context lifecycle, CPU-state
replacement, BasicBlock simplification, segment arithmetic, ARM execution/IR,
solver and LLVM remain separate. No new-unit Rust gate/diff/bench/shadow or
source activation is claimed. Load rust-anything on continuation; approval
permits implementation of this one concrete unit only.

The following notes describe the completed ADR-085 implementation checkpoint.

ADR-085 implements the user-approved ADR-084 callback-scoped registration
plan, claim `codex-callback-registration-2026-11-24` (done).
[Checkpoint](callback-registration-unit/CHECKPOINT.md) |
[Validation](callback-registration-integration/validation.json) |
[Preservation audit](callback-registration-integration/AUDIT.md) |
[Measured map](callback-registration-integration/PORT_MAP.md).

Six scoped typed registration methods delegate to the owning Context. Three
existing dispatch loops check the live length, so appended callbacks join
the current traversal after the existing tail. Preserve duplicate IDs,
concrete same-kind suppression, immediate nested visibility, committed
throw/null appends, symbolic retry and per-memory-callback LEA refresh.
No storage, removal/clear, lifecycle or production dependency change.

All 3,415 recorded cases match, including all 2,993 frozen inputs. Gate
passes 12/12 and four shadow modes have zero mismatches. Seven new
binding-free tests and three bridge tests pass. The unchanged native
matrix repeats 2,862 scenarios ten times and checks every 51,870 complete
model row and 224,202 row fields per pass. Twenty-four separate JSON traps
also match, with 240 native deterministic comparisons. Parsing uses stdlib
JSON only in the verification bridge, never production dependencies.

All 44 retained adapters freshly match 72,345 native/Rust cases. The map
contains 45 adapters and 75,760 recorded cases with unchanged source pins.
Workspace fmt, locked offline all-target checks, warnings-denied Clippy,
757 tests, debug and release builds pass. Recorded-fixture timings including
bridge/serialization: scenario 181.839 us native versus 33.378 us Rust,
5.45x; lea_scenario 7.982 us versus 3.508 us, 2.28x. Both receive a ship
verdict, geometric mean 3.52x. These include malformed requests and do not
measure direct methods, ARM execution or application speed.

The initial 5,115-file boundary is preserved through 5,109 unchanged files
and six exact approved before-images. Cargo adds only the verification
package; previous dependencies, frozen planning, recordings, generated
wrappers/shadows, source locks and historical evidence retain their bytes.
All 39 source-lock entries, 52 researched native sources, pinned checkout,
observer/dependency DLLs and the retained source-aware gate tool are checked.

Use callback-registration-unit/verify.py with isolated Python 3.14.6 as in
CHECKPOINT.md. Phases: workspace, retained, unit, bench, report. Historical
verifiers retain their original preservation boundaries; do not reseal
old evidence. Native builds and DLL-loaded phases remain separate.

Stop at this completed unit. No original source binding is activated and
no next unit started. Symbolic replacement nodes, nested appends targeting
an ancestor active kind, full registry/path/weak-owner lifetimes, disabled
read callbacks and array/aligned read branches are not newly measured.
Scoped removal/clear and Context lifecycle, CPU-state replacement, BasicBlock
simplification, segment arithmetic, ARM execution/IR, solver and LLVM remain
separate. Load rust-anything on continuation.

The following notes describe the preceding frozen ADR-084 planning checkpoint.

ADR-084 completes native planning for callback-scoped registration after
ADR-083, claim `codex-callback-registration-plan-2026-11-24` (planning done).
[Concrete plan](callback-registration-plan.md) |
[Primary-source contracts](research/callback-list-contracts.md) |
[Validation](callback-registration-planning/validation.json) |
[Measured map](callback-registration-planning/PORT_MAP.md).

Propose six scoped registration delegates and live-length traversal in three
existing loops. Native std::list append is immediately visible, including
later visits in the active traversal. Preserve existing-tail order, duplicate
IDs, same-kind concrete suppression, guarded symbolic/cross-kind nesting,
committed exception/null-return appends and per-memory-callback LEA refresh.
No production dependency, storage replacement or remove/clear API is added.

The observer freezes 2,862 scenarios with ten deterministic comparisons each,
checking all 51,870 complete source-derived rows and 224,202 row fields/pass.
Eight valid transport variants and 123 malformed requests yield 2,993 future
inputs across two bridge exports. Six scenarios actually edit memory operands
and exercise callback/LEA-refresh failures. Symbolic replacement nodes, full
registry/path/owner lifetime, array/aligned branches and appends from nested callbacks targeting an ancestor
active traversal are not newly measured. Client guards bound append
chains and symbolic recursion; production must not add traversal caps.

All 44 retained adapters rebuild and freshly match 72,345 native/Rust cases.
The measured map retains every recording source pin. Workspace fmt, locked
offline all-target check, warnings-denied Clippy, 747 tests and release build
pass. The initial 5,038-file boundary is preserved through 5,035 unchanged
files and three exact documentation before-images. Production Rust, Cargo,
recordings, generated bindings, frozen plans and historical evidence are
unchanged. Source locks, 52 researched native source files, pinned checkout,
DLLs and the retained source-aware gate executable are checked.

Use callback-registration-planning/build.py then verify.py with isolated
Python 3.14.6 as in the plan. Phases: native, workspace, retained, map, report.
Keep builds and DLL-loaded phases separate. Historical verifiers retain their
original boundaries; do not reseal old evidence. Stop for approval before
bridge generation or production implementation. No new Rust diff/gate,
benchmark, shadow or source activation is claimed. Approval permits this
one concrete unit only; load rust-anything on continuation.

Scoped removal/clear and Context lifecycle, CPU-state replacement, BasicBlock
simplification, segment arithmetic, ARM execution/IR, solver and LLVM remain
separate. CPU-state replacement retains donor callback-owner constraints.

The following notes describe the completed ADR-083 implementation checkpoint.

ADR-083 implements the user-approved ADR-082 Context/scoped mode-controls
plan, claim `codex-callback-mode-2026-11-24` (done).
[Checkpoint](callback-mode-unit/CHECKPOINT.md) |
[Validation](callback-mode-integration/validation.json) |
[Preservation audit](callback-mode-integration/AUDIT.md) |
[Measured map](callback-mode-integration/PORT_MAP.md).

Owning clear_modes and scoped set_mode/clear_modes now delegate to the
existing shared Modes state. Clear removes the PC tracking default too.
Retained AST contexts see new flags immediately; preserve old nodes, selected
owners, IDs, physical/taint state, callback order and committed failures.
No engine, suppression, storage algorithm or production dependency changes.

All 2,783 recorded cases match, including 2,572 frozen inputs. Gate passes
12/12 and four shadow modes have no mismatches. Five new binding-free tests
and two verification tests pass. The native matrix repeats 2,500 scenarios
ten times and checks all 26,700 complete model rows and 227,000 fields/pass.
Twelve additive JSON cases also match; their parser uses Python stdlib only
inside the verification bridge. Original recordings and plan stay unchanged.

All 43 retained adapters freshly match 69,562 native/Rust cases. The map
contains 44 adapters and 72,345 recorded cases with unchanged source pins.
Workspace fmt, locked offline all-target checks, warnings-denied Clippy,
747 tests, debug and release builds pass. Bridge-inclusive fixture timing:
213.302 us native, 71.440 us Rust, 2.99x. No direct mode-method, ARM execution
or application-speed claim follows from this scenario measurement.

The initial 4,933-file dirty boundary is preserved through 4,927 unchanged
files and six exact before-images. Cargo adds only the verification package;
production manifests, frozen planning, recordings, generated wrappers and
historical evidence retain their bytes. All source locks, 51 researched
native sources, pinned checkout, DLLs and the retained gate tool are checked.

Use callback-mode-unit/verify.py with isolated Python 3.14.6 as in CHECKPOINT.md.
Phases: workspace, retained, unit, bench, report. Historical verifiers keep
their original preservation boundaries; use this checkpoint's verifier and
do not reseal earlier reports. Native compilation and DLL loads stay separate.

Stop after this completed unit; no original binding is activated or next
unit started. Nested/null dispatch, array/aligned reads and full registry/
path/owner lifetime are not newly measured. Callback-list/Context lifecycle,
CPU-state replacement, BasicBlock simplification, segment arithmetic, ARM
execution/IR, solver and LLVM remain separate. Load rust-anything next.

The following notes describe the preceding frozen ADR-082 planning checkpoint.

ADR-082 completes the next native plan after ADR-081, claim
`codex-callback-mode-plan-2026-11-24` (planning done).
[Concrete plan](callback-mode-plan.md) |
[Research](research/callback-mode-contracts.md) |
[Validation](callback-mode-planning/validation.json) |
[Measured map](callback-mode-planning/PORT_MAP.md).

Propose owning clear_modes and scoped set_mode/clear_modes, delegating to
the existing shared Modes object. No architecture guard or new production
dependency. Clear removes every flag, including PC_TRACKING_SYMBOLIC;
retained AST contexts immediately see new modes, while old nodes stay intact.
Preserve ID/selected owner/taint/physical state, callback order, committed
mode edits after failures and sticky concrete retry suppression.

The observer freezes 2,500 native scenarios with ten comparisons each,
checking 26,700 complete source-derived rows and 227,000 object fields per
pass. Four valid JSON variants and 68 malformed requests yield 2,572 future
bridge inputs. The enclosing MEMORY_ARRAY write's extra ARRAY/STORE IDs
are modeled separately from the mode controls. Nested/null callbacks,
array/aligned read branches and full registry/path/owner lifetime remain
unmeasured here; finite traces do not establish whole API equivalence.

All 43 retained adapters freshly match 69,562 native/Rust cases. Workspace
fmt, locked offline all-target check, warnings-denied Clippy, 740 tests and
release build pass. The initial 4,855-file dirty boundary is preserved
through 4,852 unchanged files and three documentation before-images;
production Rust, Cargo, recordings, source pins, generated wrappers and
historical evidence are unchanged. Historical verifiers keep their old
preservation boundaries; use the new verifier without resealing old reports.

CPU-state replacement remains separate: native assignment copies donor
callback routing, and ARM32 preserves destination Thumb/IT state. The
[research](research/concrete-state-contracts.md) records the required safe
callback-owner/lifetime design before that unit can be proposed.

Use callback-mode-planning/build.py then verify.py with isolated Python
3.14.6 as in the plan, keeping native builds and DLL loads in separate
processes. Phases: native, workspace, retained, map, report. Stop for approval
before bridge generation or production implementation. No new Rust diff/
gate, benchmark, shadow or source activation is claimed. Load rust-anything
next; approval permits implementation of this one concrete unit only.

The following notes describe the completed ADR-081 implementation checkpoint.

ADR-081 implements the user-approved ADR-080 Context concretization controls,
claim `codex-concretization-controls-2026-11-24`.
[Checkpoint](concretization-controls-unit/CHECKPOINT.md) |
[Validation](concretization-controls-integration/validation.json) |
[Preservation audit](concretization-controls-integration/AUDIT.md) |
[Measured map](concretization-controls-integration/PORT_MAP.md).

ArmContext/scoped CallbackContext now expose all-register and all-memory
clears, and explicit register concretization uses native checkSymbolic error
precedence. Reuse registry container operations; preserve parent selection,
domain isolation, physical state, taint/modes, IDs, weak ownership and active
callback suppression. Automatic register-write ordering remains unchanged.
Three minimal existing-state delegates support actual taint/mode setup and
observation in the approved fixture; production dependencies are unchanged.

All 2,448 new cases match exactly, including 2,237 frozen planning inputs.
Gate passes 12/12 and four shadow modes have zero mismatches. Six binding-free
tests and two bridge tests pass. The native matrix repeats 2,163 scenarios
ten times, checking all 25,203 complete model rows and 246,966 object fields
per pass. Enum IDs reuse ADR-010 metadata. New lifetime evidence measures
expression/reference owners; new write evidence measures a valid enabled-
callback write and failure retry. Other owner/write forms are not newly
measured. Finite rows do not establish complete API/application equivalence.

Workspace fmt, locked offline all-target checks, warnings-denied Clippy,
740 tests, debug and release builds pass. All 42 retained adapters freshly
match 67,114 native/Rust cases; the map has 43 adapters and 69,562 cases with
unchanged recording source pins. Fixture benchmark including serialization
and bridge: 309.17 us native versus 108.00 us Rust, 2.86x. This does not
measure ARM execution or application speed.

The initial 4,757-file dirty boundary is preserved through 4,751 unchanged
files and six exact approved before-images. Frozen plans, recordings,
generated wrappers, source pins and historical evidence retain their bytes.
Cargo adds only this verification package. All 39 source-lock entries,
51 researched native sources, pinned checkout, observer/dependency DLLs and
the retained source-aware gate executable are checked.

Use concretization-controls-unit/verify.py with isolated Python 3.14.6 as in
CHECKPOINT.md. Phases: workspace, retained, unit, bench, report. Historical
verifiers retain their original preservation boundaries. Stop after this
unit; no original binding activation or next unit is started. Callback-list/
mode/Context lifecycle mutation, CPU-state replacement, BasicBlock
simplification, segment arithmetic, ARM execution/IR, solver and LLVM remain
separate. Load rust-anything on continuation.

The following notes describe the preceding frozen ADR-080 planning checkpoint.

ADR-080 completes the next bounded native plan after ADR-079, claim
`codex-concretization-controls-plan-2026-11-24` (planning done).
[Concrete plan](concretization-controls-plan.md) |
[Primary-source contracts](research/concretization-controls-contracts.md) |
[Validation](concretization-controls-planning/validation.json) |
[Measured map](concretization-controls-planning/PORT_MAP.md).

Propose Context/scoped all-memory/all-register controls and correction of
explicit register-concretization symbolic-engine error precedence. Reuse
existing registry operations; preserve automatic register-write ordering,
domain isolation, parent selection, weak lifetimes, counters and suppression.
All-memory directly clears containers without per-byte reads or allocation.
No new production dependency is needed.

The observer freezes 2,237 future inputs: 2,163 scenarios, four valid JSON
variants and 70 malformed requests. Each scenario has a baseline and ten
deterministic comparisons. The source-derived finite model checks every
25,203 complete rows and 246,966 object fields per pass. Enum IDs reuse
retained ADR-010 metadata. New lifetime evidence covers expression handles
and reference ASTs; new automatic-write evidence covers valid enabled-callback
writes and callback-failure retries. Other owner/write forms are not newly
measured. Finite witnesses do not establish complete API/application equivalence.

All 42 retained adapters rebuild and freshly match 67,114 native/Rust cases.
The measured map retains every recording source pin. Workspace fmt, locked
offline all-target check, warnings-denied Clippy, 732 tests and release build
pass. The initial 4,682-file dirty boundary remains preserved through 4,679
unchanged files and three exact documentation before-images. Production Rust,
Cargo, historical evidence, recordings and bindings remain unchanged. All
39 source-lock entries, 51 native source fingerprints, pinned checkout,
dependency DLLs and the retained source-aware gate executable are checked.

Use concretization-controls-planning/build.py, then verify.py with isolated
Python 3.14.6 as described in the plan. Phases: native, workspace, retained,
map, report. Keep native builds and DLL loading in separate processes.
Historical verifiers retain their original preservation boundaries.

Stop for approval before bridge generation or production implementation.
No new Rust diff/gate, benchmark, shadow or source activation is claimed.
Callback-list/mode/Context lifecycle mutation, CPU-state replacement,
BasicBlock simplification, segment arithmetic, ARM execution/IR, solver and
LLVM remain separate. Load rust-anything on continuation; approval permits
implementation of this one unit only.

The following notes describe the completed ADR-079 implementation checkpoint.

ADR-079 completes the user-approved ADR-078 memory concretization unit,
claim `codex-memory-concretization-2026-11-24` (done).
[Checkpoint](memory-concretization-unit/CHECKPOINT.md) |
[Validation](memory-concretization-integration/validation.json) |
[Preservation audit](memory-concretization-integration/AUDIT.md) |
[Measured map](memory-concretization-integration/PORT_MAP.md).

Context's direct/scoped concretization and automatic byte/access/area write
tails now dispatch lazy ARRAY and Concretization allocation callbacks.
Preserve captured-address GET despite temporary operand edits, LEA refresh,
current-array numeric index width, install/origin-before-erase order,
nested state, consumed IDs, failure prefixes, suppression and local STORE
ownership. Outer SET callbacks=false still permits synchronization callbacks.
Callback-free registry/seeding and production dependencies remain separate.

All 7,461 new cases match; gate passes 12/12 and four shadow modes have zero
mismatches. Seven new binding-free integration tests, one full-row lifetime
test and two bridge tests pass. The native observer repeats 7,136 scenarios
ten times, checking 155,304 explicit assertions over 243,404 rows per pass;
1,232 vector/pointer pairs agree. The additive lifetime matrix has 48 scenarios,
480 comparisons, 520 independently derived complete-row assertions and 3,584
fields per pass. Rust matches every lifetime row. Only explicit assertions
are independently derived; finite witnesses do not establish complete API
or application equivalence or distinguish equivalent callback-free owners.

All 41 retained adapters freshly match 59,653 native/Rust cases. The measured
map has 42 adapters and 67,114 cases with unchanged recording source pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
732 tests, debug and release builds pass. Fixture benchmark including bridge:
435.74 us native versus 326.85 us Rust, 1.33x. This does not measure ARM
execution or application speed. Native vector/pointer selectors compare two
overloads; Rust's area API remains one byte-slice method.

The initial 4,574-file dirty boundary is preserved through 4,567 unchanged
files and seven exact before-images. Frozen planning, recordings, generated
bindings, source pins and historical reports retain their bytes. Cargo adds
only this verification package; production dependencies are unchanged.
All 39 source-lock entries, 51 researched sources, pinned checkout,
observer/dependency DLLs and the retained gate executable are checked.

Use memory-concretization-unit/verify.py with the isolated Python 3.14.6 PATH
in CHECKPOINT.md. Phases: workspace, retained, unit, bench, report. Native
build and DLL-loaded phases require separate processes. Historical verifiers
retain their original preservation boundaries; use this checkpoint's verifier
and do not reseal older reports.

Stop at this completed unit. No original source binding is activated and
no next unit has started. Register/concretize-all API migration, callback-list/
mode/Context lifecycle mutation, BasicBlock simplification, segment arithmetic,
ARM execution/IR, solver and LLVM remain separate. Load rust-anything next time.

The following ADR-078 notes describe the preceding frozen planning checkpoint.

ADR-078 completes the next bounded native plan after ADR-077, claim
`codex-memory-concretization-plan-2026-11-24` (planning done).
[Concrete plan](memory-concretization-plan.md) |
[Research](research/memory-concretization-contracts.md) |
[Validation](memory-concretization-planning/validation.json) |
[Measured map](memory-concretization-planning/PORT_MAP.md).

Propose callback-aware explicit memory concretization and the shared automatic
sync tail of Context memory/byte/area writes, including scoped callbacks.
Reuse the current staged allocator and short array install/erase operations.
Preserve original-address byte GET despite temporary operand edits, LEA
refresh, lazy ARRAY, current-array numeric index width, `Concretization`
allocation, install-before-erase order, consumed IDs, nested state, weak
lifetimes and failure prefixes. Outer SET callbacks=false still permits GET
and symbolic sync callbacks. No new production dependency is needed.

The observer freezes 7,250 future bridge inputs: 7,136 scenarios, four valid
JSON variants and 110 malformed requests. Each scenario has a baseline and
ten deterministic comparisons; 1,232 native vector/pointer pairs agree.
Explicit finite assertions check 155,304 invariants over 243,404 rows per
pass. Unchecked graph/visit fields remain native regression evidence.
Focused native/Rust captured-array/variable lifetime witnesses are still
required during implementation. Vector/pointer selectors compare native
overloads; the production Rust area API remains a single byte-slice method.

All 41 retained adapters rebuild and freshly match 59,653 native/Rust cases.
The measured map retains every recording source pin. Workspace fmt, locked
offline all-target check, warnings-denied Clippy, 722 tests and release
compilation pass. The initial 4,500-file dirty boundary is preserved through
4,497 unchanged files and three exact documentation before-images. Production
Rust, Cargo files, frozen plans, generated bindings, recordings and historical
evidence are unchanged. All 39 source-lock entries, 51 researched native
sources, pinned checkout and observer/dependency DLL identities are checked.

Use memory-concretization-planning/build.py, then verify.py with the isolated
Python 3.14.6 PATH in the plan. Phases: native, workspace, retained, map, report.
Keep builds and Windows DLL-loading in separate processes. New evidence is
immutable on rerun; historical reports keep their original hashes/boundaries.

Stop for approval of this concrete unit before bridge generation or production
implementation. No new Rust diff/gate, benchmark, shadow or source activation
is claimed. Callback-free registry/seeding stays separate. Register and
concretize-all API migration, callback-list/mode/Context lifecycle mutation,
BasicBlock simplification, segment arithmetic, ARM execution/IR, solver and
LLVM remain separate. Load rust-anything on continuation; approval permits
implementation of this one unit only.

The following ADR-077 notes describe the preceding implementation checkpoint.

ADR-077 completes the approved ADR-076 instruction memory allocation unit,
claim `codex-memory-allocation-2026-11-24` (done).
[Checkpoint](memory-allocation-unit/CHECKPOINT.md) |
[Validation](memory-allocation-integration/validation.json) |
[Preservation audit](memory-allocation-integration/AUDIT.md) |
[Measured map](memory-allocation-integration/PORT_MAP.md).

Context's direct/scoped memory creation and wrapper route now stage every
allocation through existing callbacks. Preserve aligned attachment-start
reset, descending byte installation, lazy arrays, LEA optimization order,
implicit reads, captured raw SET, final-original allocation, live-ID sweep,
actual-tail returns, nested duplicates, successful prefixes and weak local
lifetimes. Callback-free registry/seeding APIs and production dependencies
are unchanged.

All 5,443 new cases match, gate passes 12/12 and four shadow modes are clean.
The native 5,120-scenario matrix repeats ten times, checking 129,168 explicit
assertions over 375,744 rows per pass. The additive lifetime matrix has 16
scenarios, 160 native comparisons and 244 independently derived full-row
assertions; Rust matches every row, including detached extracted-node and
array-cell lifetime. Seven binding-free integration tests and three bridge-crate
tests pass. Only explicit assertions are independent derivations; finite
witnesses do not establish complete API/application equivalence.

All 40 retained adapters rebuild and match 54,210 native/Rust cases. The
measured map has 41 adapters and 59,653 cases with unchanged source pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
722 tests, debug and release builds pass. Fixture benchmark: 487.22 us native versus 280.70 us Rust, 1.74x including the bridge.

The 64 array write-failure retry tails explicitly reproduce out-of-scope
automatic concretization using existing fixture primitives. Production
automatic concretization remains callback-free and has not been migrated.
The 4,393-file boundary is preserved through 4,386 unchanged files and seven
exact before-images. Frozen planning, recordings, generated wrappers and
previous evidence remain unchanged. All source/native/tool identities are
checked. Historical validation documents keep their original hashes.

Use memory-allocation-unit/verify.py with the isolated Python 3.14.6 PATH
in CHECKPOINT.md. Phases: workspace, retained, unit, bench, report. Native
build and loaded-DLL phases require separate processes. Use this checkpoint's
preservation boundary; do not reseal old reports.

Stop at this completed unit. No original binding activation or next unit
has occurred. Other concretization allocations, callback-list/mode/Context
lifecycle mutation, BasicBlock simplification, segment arithmetic, ARM
execution/IR, solver and LLVM remain separate. Load rust-anything next time.

The following ADR-076 notes describe the preceding frozen planning checkpoint.

ADR-076 completes the next bounded native plan after ADR-075, claim
`codex-memory-allocation-plan-2026-11-24`.
[Concrete plan](memory-allocation-plan.md) |
[Research](research/memory-allocation-contracts.md) |
[Validation](memory-allocation-planning/validation.json) |
[Measured map](memory-allocation-planning/PORT_MAP.md).

The proposed single unit is callback-aware instruction memory allocation:
existing `ArmContext::create_memory_expression`, its scoped counterpart and
the memory arm of `create_expression`. Reuse current production crates,
Context's staged allocator and short registry install operations. Preserve
aligned attachment-start reset (including excluded nested IDs), descending
byte callbacks, lazy array initialization and effective-index behavior,
implicit register reads, store effects, captured raw SET, final-original
allocation and live-ID sweeping. Return the actual instruction vector tail;
preserve duplicate attachments, consumed IDs, weak local ownership, nested
state and partial failures. Callback-free registry/seeding stays separate.

The new observer freezes 5,232 future bridge inputs: 5,120 scenarios,
four valid JSON variants and 108 malformed requests. Each scenario has a
baseline and ten deterministic comparisons, and all 2,560 direct/wrapper
pairs agree. The finite model checks 129,168 explicit assertions across
375,744 rows per pass, including aligned nested-ID exclusion, prefix errors,
raw-write capture and previous-byte expression lifetime. Only explicit
assertions are independently derived; other complete rows are regression
evidence. Extracted-node and array-cell lifetime requirements still need
focused native/Rust implementation witnesses. Preserve the native zero-LEA
optimization-before-width-check behavior described in the research.

The measured map contains 40 retained adapters and 54,210 cases, retaining
all recording source pins. All 40 adapters are rebuilt and freshly match
54,210 cases in native code and Rust. Workspace fmt, locked offline
all-target check, warnings-denied Clippy, 712 tests and release build pass.
All 39 source-lock entries and 51 researched native sources remain checked.
The 4,320-file baseline permits only MAP,
HANDOFF and DECISIONS changes with exact before-images; 4,317 prior files,
production Rust, Cargo files and historical evidence retain their bytes.
All source-lock entries, researched source fingerprints, pinned checkout
and native dependency binary identities are checked. Historical verifiers
retain their original preservation boundaries; use the new checkpoint's
verify.py rather than resealing old reports.

Reproduce with memory-allocation-planning/build.py, then verify.py using
the isolated Python 3.14.6 PATH shown in the plan. Phases are native,
workspace, retained, map and report. Keep native build and DLL-loaded
phases in separate processes; evidence is immutable on subsequent runs.

Stop for approval of this concrete unit before bridge generation or
production implementation. No new Rust bridge, diff, gate, benchmark,
shadow or source activation is claimed. Other concretization allocations,
callback-list/mode/Context lifecycle mutation, BasicBlock simplification,
segment arithmetic, ARM execution/IR, solver and LLVM remain separate.
Load rust-anything on continuation; after approval implement this unit only.

The following ADR-075 notes describe the preceding implementation checkpoint.

ADR-075 completes the approved ADR-074 memory-area symbolization unit,
claim `codex-memory-area-symbolization-2026-11-24`.
[Implementation](memory-area-symbolization-unit/CHECKPOINT.md) |
[Validation](memory-area-symbolization-integration/validation.json) |
[Preservation audit](memory-area-symbolization-integration/AUDIT.md) |
[Measured map](memory-area-symbolization-integration/PORT_MAP.md).

`ArmContext::symbolize_memory_area(u64, usize) -> Result<(), String>` and
its scoped CallbackContext counterpart are available. Check the engine even
for empty ranges, then use the current callback-aware direct operation for
ascending fresh one-byte operands with empty aliases. Drop each returned
variable before the next iteration. Both targets wrap addresses as u64.
Keep mutable read operands, captured raw writes, nested state, independent
IDs, weak lifetime, concrete suppression and first-error prefix effects.
A scalar replacement in the current array can fail at the next byte; no
eager validation is added. Callback-free registry and seeding APIs stay separate.

All 2,940 cases match, including the 2,729 frozen inputs. Gate passes 12/12;
four shadow modes each replay every case without mismatches, including a
checked per-unit original override. Seven binding-free tests and two bridge
tests pass. The native model repeats 2,626 scenarios ten times, checking
323,682 independent assertions per pass; the unchanged lifetime validator
checks 640 assertions in 192 frozen scenarios. Complete recorded rows match
Rust exactly. Only asserted fields are independently derived. Later-byte
physical mutation is covered by a Rust test, without an added native scenario.

All 39 retained adapters freshly match 51,270 native/Rust cases. The map
contains 40 adapters and 54,210 cases. Workspace fmt, locked offline
all-target check, warnings-denied Clippy, 712 tests, debug and release builds
pass. Fixture calls including the bridge measure 668.48 us native versus
464.89 us Rust, 1.44x; this does not measure ARM execution or application speed.

The initial 4,224-file dirty boundary is preserved through 4,217 unchanged
files and seven approved before-images. Cargo adds only the verification
package; production dependencies and previous evidence are unchanged.
All 39 source-lock entries, 51 researched sources, native identities,
recordings and generated bindings remain checked. Historical verifiers
retain their old boundaries; use memory-area-symbolization-unit/verify.py
for this checkpoint, with the isolated Python 3.14.6 PATH in CHECKPOINT.md.
Phases are workspace, retained, unit, bench and report. Keep native build
and DLL-loaded phases in separate processes.

Stop at this implementation checkpoint. No original source binding is
activated and no next unit is started. Other instruction/concretization
allocation hooks, callback-list/mode/Context lifecycle mutation, BasicBlock
simplification, segment arithmetic, ARM execution/IR, solver and LLVM
remain separate. The next bounded unit needs its own concrete plan and
approval. Load rust-anything on continuation.

The following ADR-074 notes describe the preceding frozen planning checkpoint.

ADR-074 completes native planning after ADR-073, claim
`codex-memory-area-symbolization-plan-2026-11-24`.
[Concrete plan](memory-area-symbolization-plan.md) |
[Research](research/memory-area-symbolization-contracts.md) |
[Validation](memory-area-symbolization-planning/validation.json) |
[Measured map](memory-area-symbolization-planning/PORT_MAP.md).

The next proposed single unit is callback-aware memory-area symbolization:
`ArmContext::symbolize_memory_area(u64, usize) -> Result<(), String>` and its
scoped CallbackContext counterpart. Check the engine even for empty ranges,
then call the existing ADR-073 direct operation for ascending fresh one-byte
operands with empty aliases. Drop each returned variable before the next
iteration. Preserve u64 wraparound on both targets, original range inputs
despite operand mutation, first-error prefix effects, nested state, consumed
IDs and concrete callback suppression. Replacing an array with a scalar can
fail at the next byte; do not validate eagerly. Keep callback-free APIs.

The native observer freezes 2,729 future bridge inputs: 2,626 scenarios,
four valid transport variants and 99 malformed requests. Every scenario
has ten deterministic comparisons; the finite model checks 323,682 explicit
assertions over 392,802 rows per pass. An additional validator checks 640
lifetime assertions in 192 existing scenarios without changing the frozen
model. Unchecked fields remain native regression evidence. The corpus
does not model every inherited direct-operation case or earlier-callback
mutation of later physical bytes; add the latter as an implementation test.

All 39 retained adapters freshly match 51,270 native/Rust cases. Workspace
fmt, locked offline all-target check, warnings-denied Clippy, 703 tests and
release compilation pass. The initial 4,149-file dirty boundary is preserved
through 4,146 unchanged artifacts and three documentation before-images.
All 39 source-lock entries, researched native sources and DLL identities
remain checked. Production Rust, Cargo files, prior frozen evidence and
generated bindings remain unchanged; historical reports are not resealed.

Reproduce with memory-area-symbolization-planning/build.py, then verify.py
using the isolated Python 3.14.6 PATH shown in the plan. Phases are native,
lifetime, workspace, retained, map and report; keep native builds and DLL
loading in separate processes. Evidence is immutable on subsequent runs.

Stop for approval of this concrete unit before bridge generation or production
implementation. No new Rust diff, gate, shadow, benchmark or source activation
is claimed. Other instruction/concretization allocation hooks, callback-list/
mode/Context lifecycle mutation, BasicBlock simplification, segment arithmetic,
ARM execution/IR, solver and LLVM remain separate. Load rust-anything on
continuation; after approval implement this unit only.

The following ADR-073 notes describe the preceding implementation checkpoint.

ADR-073 completes the approved ADR-072 direct memory-symbolization unit,
claim `codex-memory-symbolization-2026-11-24`.
[Implementation](memory-symbolization-unit/CHECKPOINT.md) |
[Validation](memory-symbolization-integration/validation.json) |
[Preservation audit](memory-symbolization-integration/AUDIT.md) |
[Current measured map](memory-symbolization-integration/PORT_MAP.md).

ArmContext and scoped CallbackContext expose callback-aware `symbolize_memory`
with a mutable MemoryAccess and the outer VariableHandle result. Preserve
pre-GET address/size snapshots, the live post-callback operand, immediate weak
variable publication, one captured raw SET before expression allocation,
aligned cache key/origin differences, lazy array initialization and descending
byte installation with address wraparound. Numeric STORE indices follow the
current array's index width after callbacks. Do not add eager assignment-width
validation, instruction effects or an attachment sweep. Keep nested state,
consumed IDs, suppression, partial failures and weak AST/value lifetimes.

The additive `on_memory_read_mut` shares the existing ordered read callback
list; `on_memory_read` keeps its immutable signature. Short registry seams
release state borrows before callbacks. Callback-free seeding remains
separate; the scoped memory-variable value helper also delegates to existing
callback-free synchronization. Caller-held mutable variable borrows return
an explicit value-update error, outside any native borrow-equivalence claim.

All 3,819 new cases match, including 3,608 frozen inputs; gate passes 12/12
and four shadow modes have zero mismatches. The main native observer repeats
3,520 scenarios ten times with 179,472 independent assertions per pass.
All 288 frozen supplemental scenarios are replayed natively ten times and
also compared exactly in Rust tests. All 38 retained adapters freshly match
47,451 native/Rust cases; the measured map has 39 adapters and 51,270 cases.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
703 tests, debug and release builds pass. The fixture benchmark including
the bridge is 497.46 us native versus 262.98 us Rust, 1.89x; it does not
measure ARM execution or application speed.

The initial 4,049-file dirty boundary is preserved through 4,041 unchanged
files and eight exact before-images. Cargo adds only the verification package;
production dependencies, frozen plans, recordings, generated wrappers,
historical verifiers and native identities are unchanged. All 39 source-lock
entries and 50 researched-source fingerprints remain checked. Reproduce with
memory-symbolization-unit/verify.py using the isolated Python 3.14.6 PATH in
CHECKPOINT.md. Phases are workspace, retained, unit, bench and report; keep
Windows DLL-loading and build phases in separate processes.

Stop at this implementation checkpoint. No source binding is activated and
no next unit is started. The memory-area overload, other instruction/
concretization allocation hooks, callback-list/mode/Context lifecycle mutation,
BasicBlock simplification, segment arithmetic, ARM execution/IR and solver/LLVM
remain separate. The next bounded unit needs its own concrete plan and
approval. Load rust-anything on continuation.

The following ADR-072 notes describe the preceding frozen planning checkpoint.

ADR-072 completes native planning for the next bounded unit after ADR-071,
claim `codex-memory-symbolization-plan-2026-11-24`.
[Concrete plan](memory-symbolization-plan.md) |
[Primary-source research](research/memory-symbolization-contracts.md) |
[Validation](memory-symbolization-planning/validation.json) |
[Current measured map](memory-symbolization-planning/PORT_MAP.md).

Propose direct callback-aware `symbolize_memory` on ArmContext and scoped
CallbackContext, returning the outer VariableHandle. Cover bitvector, aligned,
array and array/aligned mode combinations. Keep the mutable operand and
pre-GET address/size snapshot separate; preserve one captured raw SET before
expression allocation, aligned-cache key/origin differences, lazy arrays,
descending byte installation, nested counters, partial failures and weak
AST-value lifetime. Direct symbolization does not validate replacement widths
through assignment or create instruction effects. No new production crate
or dependency is required; callback-free seeding stays available.

The main native observer covers 3,520 scenarios with ten comparisons each;
3,608 frozen inputs include valid and malformed transport. The finite model
checks 179,472 explicit independent assertions over 195,200 rows per pass.
A separate 256-scenario observer covers ONLY_ON_SYMBOLIZED filtering and
actual LEA refresh, with ten comparisons each and 10,992 checks including
determinism. Unchecked AST traversal and other fields remain native regression
evidence. Another 32 scenarios with ten comparisons each and 736 checks cover
callback-supplied array index widths and later projection errors. All 38
retained adapters freshly match 47,451 native/Rust cases.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
690 tests and release compilation pass. Recording source pins are unchanged.

The initial 3,964-file dirty boundary is preserved through 3,961 unchanged
files and three exact documentation before-images. Production Rust, Cargo
files, frozen plans, recordings, generated wrappers and historical verifiers
are unchanged. Check all 39 source-lock entries, 50 researched native sources
and observer/native binary identities. Reproduce with memory-symbolization-
planning/build.py, extras/build.py, array-width/build.py and verify.py using
the isolated Python 3.14.6 PATH in the plan. Phases: native, extras, array-width,
workspace, retained, map, report. Keep build and Windows DLL-loading phases
in separate processes.

Stop for approval of this concrete unit before bridge generation or production
edits. No new Rust bridge, diff, gate, benchmark or source activation is
claimed. The memory-area overload, remaining instruction/concretization
allocation hooks, callback-list/mode/Context lifecycle mutation, BasicBlock
simplification, segment arithmetic, ARM execution/IR and solver/LLVM remain
separate. Load rust-anything on continuation.

The following notes describe the preceding implementation checkpoint.

ADR-071 completes the approved ADR-070 register-symbolization unit, claim
`codex-register-symbolization-2026-11-23`.
[Implementation](register-symbolization-unit/CHECKPOINT.md) |
[Validation](register-symbolization-integration/validation.json) |
[Preservation audit](register-symbolization-integration/AUDIT.md) |
[Current measured map](register-symbolization-integration/PORT_MAP.md).

ArmContext and scoped CallbackContext now expose callback-aware
`symbolize_register`, returning the outer VariableHandle. Preserve weak
variable publication before preservation reads, zero AST value during those
reads, captured-value update before the first raw write, later expression
reservation/publication and owner installation before the second raw write.
Keep the insertion root alive through both writes and return. A returned
variable may outlive its AST and produce the exact dead-value error. Nested
state and consumed IDs survive failures; concrete-kind suppression remains
set after callback errors. The shared value updater returns explicit errors
for caller-held mutable variable borrows. Callback-free seeding stays separate.

All 1,659 new cases match, including every frozen input. Gate passes 12/12;
four shadow modes each replay all cases with zero mismatches. All 37 retained
adapters freshly match 45,792 native/Rust cases. The map contains 38 adapters
and 47,451 cases. Workspace fmt, locked offline all-target check,
warnings-denied Clippy, 690 tests, debug and release builds pass. Twelve
binding-free tests and two bridge tests cover stage order, failures,
suppression, weak lifetimes and strict transport tokens. The fixture benchmark
is 201.91 us native versus 30.92 us Rust, 6.53x, including bridge transport and
serialization; it does not measure ARM execution or application speed.

The unchanged observer repeats 1,368 native scenarios ten times and checks
74,992 independent assertions per pass. Six supplementary owner-mutation
scenarios repeat ten times and check 54 independently specified rows per
pass. Intermediate AST traversal and unchecked fields remain native regression
evidence. Native undefined behavior and the preceding scope exclusions remain.

The initial 3,766-file boundary is preserved through 3,759 unchanged artifacts
and seven exact before-images. Cargo adds only the new verification package;
production dependencies are unchanged. Frozen plans, source locks, recordings,
generated wrappers, native source/binary identities and historical verifiers
remain checked. Reproduce with register-symbolization-integration/build.py
and register-symbolization-unit/verify.py using the isolated Python 3.14.6 PATH
in CHECKPOINT.md. Phases are workspace, retained, unit, bench and report;
keep Windows DLL-loading and build phases in separate processes.

Stop at this implementation checkpoint. No source activation or next unit is
performed. Memory symbolization, memory/array/aligned/concretization allocation,
callback-list/Context lifecycle mutation, BasicBlock simplification, segment
arithmetic, ARM execution/IR and solver/LLVM remain separate. The next bounded
unit needs its own concrete plan and approval. Load rust-anything on continuation.

The following ADR-070 notes describe the preceding frozen planning checkpoint.

ADR-070 completes the next native planning checkpoint after ADR-069, claim
`codex-register-symbolization-plan-2026-11-23`.
[Concrete plan](register-symbolization-plan.md) |
[Primary-source research](research/register-symbolization-contracts.md) |
[Validation](register-symbolization-planning/validation.json) |
[Current measured map](register-symbolization-planning/PORT_MAP.md).

The proposed unit adds callback-aware `symbolize_register` to ArmContext and
its scoped CallbackContext, returning the existing VariableHandle. Keep the
explicit `_without_callbacks` seed and standalone registry helper unchanged.
Native variable publication precedes preservation reads and the first raw
write; expression reservation follows that write. The second raw write sees
the installed owner and uses a captured value. Preserve nested counter/state
effects, partial failures and concrete-kind suppression. Keep the insertion
root alive through both writes and return, unlike ADR-069's early release.
A returned variable handle can outlive its AST and report a dead-value error.

The observer covers 1,368 scenarios in 19 modes across both ARM targets,
with ten deterministic comparisons each. Four valid transport variants and
76 malformed requests produce 1,448 frozen inputs. Its finite model checks
74,992 independently derived assertions across 28,928 observation rows per
pass. Intermediate AST traversal and unchecked fields remain native
regression evidence. All 37 retained adapters freshly match 45,792 native/Rust
cases. Workspace format, locked offline all-target check, warnings-denied
Clippy, 676 tests and release build pass. The isolated map preserves all
recording source pins.

The initial 3,743-file boundary is preserved through 3,740 unchanged files
and three documentation before-images. Production sources, Cargo files,
previous plans/recordings/generated wrappers and historical verifiers are
unchanged. All 39 source-lock entries and native source/binary identities are
checked. Reproduce with register-symbolization-planning/build.py, then its
verify.py using the isolated Python 3.14.6 PATH in the plan. Phases: native,
workspace, retained, map, report; keep build/DLL-loaded phases separate.

Stop for approval of this concrete unit before bridge generation or
production edits. No new Rust diff, gate, benchmark or source activation is
claimed. Memory symbolization and other implicit allocation paths,
callback-list/Context lifecycle mutation, BasicBlock simplification, segment
arithmetic, ARM execution/IR and solver/LLVM remain separate. Load
rust-anything on continuation.

The following ADR-069 notes describe the preceding implementation checkpoint.

ADR-069 completes the approved ADR-068 instruction register allocation unit,
claim `codex-register-allocation-2026-11-23`.
[Implementation](register-allocation-unit/CHECKPOINT.md) |
[Validation](register-allocation-integration/validation.json) |
[Preservation audit](register-allocation-integration/AUDIT.md) |
[Current measured map](register-allocation-integration/PORT_MAP.md).

The existing Context and scoped callback view now route REGISTER allocation
and optimization-extension auxiliaries through the staged allocator. Preserve
the initial counter before implicit reads, reserve/publish timing, nested
state, weak expiry, raw-write capture and original written-effect identity.
Release the insertion temporary before assignment: retaining it caused four
auxiliary-lifetime mismatches when write callbacks replaced the owner's root.
The corrected implementation preserves the frozen recordings and returns the
actual final attached owner, including later nested allocations.

All 1,361 new cases match exactly, including the 1,150 frozen inputs. Gate
passes 12/12 and all four shadow modes have zero mismatches. All 36 retained
adapters freshly match 44,431 native/Rust cases; the measured map contains
37 adapters and 45,792 cases. Workspace format, locked offline all-target
check, warnings-denied Clippy, 676 tests, debug and release builds pass.
Eight binding-free tests and two bridge tests cover the new behavior. The
fixture benchmark is 167.98 us native versus 18.53 us Rust, 9.07x, including
serialized transport/setup/output; it does not measure instruction execution
or application speed.

The unchanged observer repeats 1,080 scenarios ten times and independently
checks 32,876 explicit assertions per pass. Six supplemental native scenarios
repeat ten times, checking 52 independently specified rows for owner mutation
and captured writes. Intermediate AST walks and unchecked fields remain
native regression evidence. ADR-029's pointer-order exclusions remain in force.

The initial 3,703-file boundary is preserved through 3,697 unchanged files and
six exact before-images, retaining dirty work, frozen plans, source locks,
recordings, wrappers and old verifiers. The workspace/lockfile add only the
new verification bridge; production dependencies are unchanged. Reproduce
with register-allocation-integration/build.py and register-allocation-unit/
verify.py using the isolated Python 3.14.6 PATH setup in CHECKPOINT.md. Phases
are workspace, retained, unit, bench and report. Keep Windows DLL-loading and
build phases in separate processes; preserve older verifier boundaries.

Stop at this implementation checkpoint. No source activation or subsequent
unit was performed. Callback-free registry helpers/seeding, register
symbolization, memory/array/aligned/concretization allocation, callback-list
or Context lifecycle mutation, BasicBlock simplification, segment arithmetic,
ARM execution/IR and solver/LLVM remain separate. The next bounded unit needs
its own concrete plan and approval. Load rust-anything on continuation.

The following ADR-068 notes describe the preceding frozen planning checkpoint.

ADR-068 completes the next native planning checkpoint after ADR-067, claim
`codex-register-allocation-plan-2026-11-23`.
[Concrete plan](register-allocation-plan.md) |
[Validation](register-allocation-planning/validation.json) |
[Research](research/register-allocation-contracts.md) |
[Measured map](register-allocation-planning/PORT_MAP.md).

Propose callback-aware instruction register allocation and the existing
OperandWrapper register route. Reuse the staged allocator for the REGISTER
owner and optimization-extension auxiliaries. Keep ID capture before insertion,
reserve/publish timing, nested callbacks, weak cleanup, partial failure,
captured raw-write values, original input identity, duplicate live-ID attachment
and actual-tail return. Register symbolization, callback-free registry helpers,
memory/array/aligned/concretization allocation and ARM execution remain separate.

The observer covers 1,080 scenarios with a baseline plus ten deterministic
comparisons each. There are 1,150 frozen inputs, 32,876 independently derived
assertions across 22,968 observation rows per pass, and 540 identical
direct/wrapper pairs. Intermediate AST walks and unchecked fields remain
native regression evidence. ADR-029's equivalent-register pointer-order
boundary applies only to written-effect tie order; membership is preserved.

All 36 retained adapters freshly match 44,431 native/Rust cases. The new
isolated measured map checks unchanged recording source pins. Workspace
format, locked offline all-target check, warnings-denied Clippy, 666 tests
and release compilation pass. The 3,634-file initial boundary is preserved
as 3,631 unchanged files plus three exact documentation before-images; all
39 source-lock entries and native binary identities are checked. Production
Rust, manifests/lockfile and earlier evidence remain unchanged.

Reproduce with `python rust/register-allocation-planning/build.py`, then
`python rust/register-allocation-planning/verify.py` using the isolated Python
3.14.6 PATH setup in the plan. Phases are native, workspace, retained, map and
report; keep builds and Windows DLL-loading phases in separate processes.
Do not update older verifiers to accept later documentation changes.

Stop at this concrete planning checkpoint for approval before bridge
generation or production implementation. No new Rust diff, gate, benchmark
or source activation is claimed. Load rust-anything on continuation.

The following notes describe preceding frozen checkpoints.

ADR-067 completes the approved implementation checkpoint for ADR-066.
[Plan](symbolic-allocation-plan.md) |
[Implementation](symbolic-allocation-unit/IMPLEMENTATION_STATUS.md) |
[Validation](symbolic-allocation-integration/validation.json) |
[Preservation audit](symbolic-allocation-integration/AUDIT.md).

The 325-case bridge diff and all four shadow modes pass with zero mismatches.
The 35 retained adapters freshly match 44,106/44,106 cases. Workspace format,
locked offline all-target check, warnings-denied Clippy, 666 tests and the
release build pass. The source-aware unit gate passes 12/12, and the scenario
bridge benchmark measured 81.25x. See the validation receipt for the full gate
result.

The production slice adds ID reservation/publication staging, callback-aware
generic volatile creation and nested-safe instruction attachment. Registry
seeding and implicit register, memory, array, aligned and concretization paths
remain callback-free. Stop at this checkpoint; no source binding was activated.
The next unit needs a separate plan and approval.

ADR-065 completes the user-approved ADR-064 direct solver-free AST
simplification and explicit symbolic callback dispatch unit, claim
`codex-symbolic-simplification-2026-11-23` (2026-11-23).
[Implementation](symbolic-simplification-unit/CHECKPOINT.md) |
[Validation](symbolic-simplification-unit/validation.json) |
[Preservation audit](symbolic-simplification-integration/AUDIT.md).

All 765 new cases match exactly, including every one of the 554 frozen inputs.
Four shadow modes each reproduce all cases with zero mismatches; the new and
all 34 retained gates pass 12/12. All 43,341 retained cases freshly match native
code and rebuilt Rust. The measured map contains 35 adapters and 44,106 exact
cases. Workspace format, locked offline all-target check, Clippy with warnings
denied, 660 tests, debug modules and release compilation pass. Tests include a
20,000-level AST walk and release on a 256 KiB thread stack.

The bridge-inclusive fixture benchmark is 133.80 us native versus 44.48 us Rust,
3.01x. It measures serialized fixture calls, context setup, transport and
printing; it does not measure ARM execution or whole-application speed.
Tool verdict: Ship it: every function is faster in Rust, call included.

Production adds `simplify_ast_with`, callback-free `SymbolicRegistry::simplify`,
`CallbackKind::SymbolicSimplification` and ordered AST-returning callbacks.
`ArmContext` and its scoped callback view expose direct `simplify` and root-only
`process_ast_callbacks`. Keep FIFO edge-occurrence visits without deduplication,
returned-owner chains, zero-width root handling, logical children, reference
boundaries, exact identity and partial mutation/error order. Symbolic callbacks
are unsuppressed and support bounded nesting without carrying graph, registry,
CPU, instruction or callback-list borrows across user code. Direct simplify
checks symbolic state before null-root validation; explicit dispatch uses an
optional owner and aggregate callback guard without requiring an architecture.

The unchanged source-pinned observer repeats 400 scenarios ten times.
Its finite model checks 33,678 explicit invariants/modeled fields across 7,414
non-printer observation rows per pass, with 1,014 exact printer rows. Only
asserted fields are independently derived; hashes, levels, parent counts and
other unchecked observations remain native regression evidence.

The initial 2,743-file boundary is preserved as 2,734 unchanged files and nine
exact before-images, retaining dirty work, all 39 source-lock entries, frozen
plans, recordings and generated bindings. A ninth source was archived before
adding two exhaustive-match compatibility arms to the old concrete-only helper;
its parser and recorded domain remain unchanged. Downstream exhaustive matches
over the public `CallbackKind` enum also need the new arm. The workspace and
lockfile add only the new verification bridge; production dependencies are
unchanged. Older verifiers retain their historical preservation boundaries.

Reproduce with `python rust/symbolic-simplification-unit/verify.py` using the
isolated Python 3.14.6 PATH setup in CHECKPOINT.md. Phases are workspace,
retained, unit, gates, bench and report. Build before loading Windows DLLs and
keep phases in separate processes. The final report checks that gated copies
match current production/test sources and hashes documentation and evidence.

Stop at this implementation checkpoint. Existing expression allocation remains
explicitly callback-free; automatic hooks, reserved IDs and staged allocation
need another unit. Arbitrary callback graph edits beyond returned replacements,
callback-list/lifecycle mutation during dispatch, BasicBlock simplification,
segment arithmetic, ARM execution/IR and solver/LLVM remain separate. No source
activation or subsequent unit was performed. Native undefined behavior and
ADR-029's pointer-order exclusions remain in force. Finite witnesses and fixture
timing do not prove complete public API/application equivalence. Load
rust-anything before continuing.

The following ADR-064 notes describe the preceding frozen planning checkpoint.

ADR-064 completes native planning for direct solver-free AST simplification
and explicit symbolic callback dispatch, claim
`codex-symbolic-simplification-plan-2026-11-23` (2026-11-23).
[Concrete plan](symbolic-simplification-plan.md) |
[Validation](symbolic-simplification-planning/validation.json) |
[Primary-source research](research/symbolic-simplification-contracts.md).

The proposed unit reuses the binding-free graph and scoped Context callbacks.
Preserve FIFO edge-occurrence traversal, returned-owner callback chains,
zero-width root handling, logical children, reference boundaries, exact identity,
partial mutations/errors and bounded unsuppressed symbolic reentrancy. Explicit
AST dispatch needs an optional owner and aggregate callback guard; direct
simplify checks configured symbolic state before null-root validation.
Automatic expression creation remains callback-free in this slice; ID
reservation and callback-safe allocation continuations need a later plan.

The source-pinned observer repeats 400 scenarios ten times identically.
There are 554 frozen inputs, 33,678 invariant/modeled-field checks over 7,414
non-printer observation rows, and 1,014 exact three-printer rows per pass.
Only the model's explicit assertions/trace fields are independently derived;
hashes, levels, parent counts and other unchecked fields remain native evidence.
The initial summary's error-label/message reporting correction is archived;
no requests, outputs, fixture or model sources changed for that correction.

All 34 retained adapters freshly pass 43,341 cases in native and rebuilt Rust.
Workspace format, locked offline all-target check, Clippy with warnings denied,
647 tests, debug modules and release build pass. The measured adapter map uses
verified historical diff receipts for byte-matched current ports; native/Rust
replay is fresh. No new bridge, Rust diff, gate or benchmark is claimed.

The boundary preserves 2,668 prior files in place, three exact documentation
before-images and all 39 source-lock entries, including existing dirty work.
Production Rust, Cargo manifests/lockfile and earlier evidence are unchanged.
Reproduce with the plan's isolated Python 3.14.6 setup, build.py and verify.py.
Parts are native, workspace, retained, map and report; keep Windows DLL-loading
phases in separate processes. Do not rewrite historical verifiers.

Stop at this concrete single-unit planning checkpoint for approval before
bridge generation or production implementation. Arbitrary callback-driven graph
edits beyond returned replacements need separately frozen witnesses. Automatic
allocation hooks, callback-list/lifecycle mutation during dispatch, BasicBlock
simplification, segment arithmetic, ARM execution/IR and solver/LLVM remain
separate. Load rust-anything on continuation.

The following ADR-063 notes describe the preceding implementation checkpoint.

ADR-063 completes the approved instruction-associated memory creation and
complete OperandWrapper dispatch unit, claim `codex-instruction-memory-write-2026-11-23`.
[Implementation](instruction-memory-write-unit/CHECKPOINT.md) |
[Validation](instruction-memory-write-unit/validation.json) |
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

Production shares the existing registry preparation/finish stages, raw Context
writes and callback dispatcher. The operand-aware MemoryState boundary on both
real ARM CPUs preserves safe custom bit ranges and late validation. Callback
mutation, exact owners, current metadata, nested attachment and partial failures
survive. The unchanged observer repeats 1,276 scenarios ten times, with 126,198
independent invariant assertions, 73,662 semantic rows and 45,720 exact printer
rows per pass. Read the checkpoint for finite-model and pointer-order limits.

The implementation boundary preserves 2,575 prior files, twelve approved
before-images and all 39 source-lock entries. Generated wrappers/recordings,
frozen native plans and existing dirty work remain preserved. The root
workspace/lockfile add only this bridge; production dependencies are unchanged.
Reproduce with `python rust/instruction-memory-write-unit/verify.py` using the
isolated Python 3.14.6 PATH setup in CHECKPOINT.md. Parts are workspace, retained,
unit, gates, bench and report. Older verifiers retain historical boundaries;
do not rewrite them to accept later implementation or documentation.

Stop at this implementation checkpoint. No source activation or subsequent
unit was performed. Segment arithmetic, simplification/other symbolic callbacks,
callback-list/lifecycle mutation, arbitrary external operand mutation during
dispatch, ARM execution/IR, solver and LLVM remain separate. The next bounded
unit needs its own concrete plan and go-ahead. Load rust-anything on continuation.

The following ADR-062 notes describe the preceding frozen planning checkpoint.

ADR-062 completes the next bounded native planning checkpoint after ADR-061,
claim `codex-instruction-memory-write-plan-2026-11-23` (2026-11-23).
[Concrete plan](instruction-memory-write-plan.md) |
[Validation](instruction-memory-write-planning/validation.json) |
[Research](research/instruction-memory-write-contracts.md).

The proposed unit adds direct instruction-associated memory creation and
complete OperandWrapper creation dispatch to the existing binding-free registry,
ARM Context and scoped callback view. Reuse ADR-061 for wrapped registers.
Implementation and bridge generation await approval of this concrete plan.

Keep the native order: optional aligned allocation and attachment-ID reset;
descending byte/array owners; completed implicit segment/base/index reads;
store effect; captured raw CPU write; final original-store expression; live-ID
attachment. Creation has no exact node-width guard. Preserve late value errors,
earlier state on callback failure, sticky suppression, weak lifetimes and exact
input identity. Array mode consumes an existing LEA without refresh and retains
live indexes only under SYMBOLIZE_STORE. Aligned owners and their auxiliaries
are excluded from this call's attachments; a fresh lazy ARRAY is included.
Reuse `write_physical`, not the ordinary setter that concretizes memory.
Shared instruction borrows must not span implicit-read or memory-write callbacks.

The source-pinned observer repeats 1,276 scenarios ten times identically.
There are 1,430 frozen inputs, 126,198 independent assertions, 73,662 semantic
rows and 45,720 exact printer rows per pass. Four valid transport variants and
150 malformed requests complete the input corpus. ADR-029's accepted
equivalent-key membership boundary stabilizes only pointer-tied store members
by old/current node identity; both members and values remain checked. Full
printer strings and unchecked fields remain native regression evidence.
All 33 retained adapters freshly match 41,700 cases in native and rebuilt Rust.
Workspace format, locked offline all-target check, Clippy with warnings denied,
635 tests, debug modules and release compilation pass. The measured adapter
map uses verified historical diff receipts for byte-matched current ports;
the native/Rust replay is fresh. No new Rust diff, gate or benchmark is claimed.

The baseline preserves 2,516 prior files, three exact documentation before-images
and all 39 source-lock entries, including dirty ADR-055/057/059/061 work.
Production Rust, Cargo manifests/lockfile and all prior evidence remain unchanged.
Older verifiers retain historical preservation boundaries; use the new verifier
for this checkpoint instead of rewriting old scripts to accept later docs.

Reproduce with `python rust/instruction-memory-write-planning/build.py`, then
`python rust/instruction-memory-write-planning/verify.py`, using the isolated
Python 3.14.6 PATH setup in the plan. Parts are `native`, `workspace`, `retained`,
`map` and `report`; separate processes keep loaded Windows DLLs out of builds.

Stop at this concrete planning checkpoint for approval of this single unit.
Arbitrary external operand mutation during dispatch, callback-list/lifecycle
mutation, simplification/other symbolic callbacks, segment address arithmetic,
ARM instruction execution/IR, solver and LLVM remain separate. Native undefined
behavior and ADR-029's pointer-order boundary remain excluded. Load rust-anything
on continuation.

The following ADR-061 notes describe the preceding implementation checkpoint.

ADR-061 completes the user-approved instruction-associated register/volatile
expression creation unit, claim `codex-instruction-expression-2026-11-23`
(2026-11-23). [Implementation](instruction-expression-unit/CHECKPOINT.md) |
[Validation](instruction-expression-unit/validation.json) |
[Preservation audit](instruction-expression-integration/AUDIT.md) |
[Frozen plan](instruction-expression-plan.md).

The existing binding-free registry now creates register/volatile expressions,
attaches live new IDs in order and returns the actual final shared owner.
ARM Context and scoped callback APIs use `InstructionHandle` with brief
fallible borrows. Parent/flag resolution follows canonical CPU IDs and native
custom byte/word insertion. Assignment zero-extends; symbolization preserves
parent bits. Raw write callbacks see the installed owner and old physical
value; captured concrete values, callback owner replacement, late metadata,
partial failures, sticky suppression and duplicate shared aliases are retained.
Written effects retain the original operand and exact input node.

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

The baseline preserves 2,433 prior files and eight exact approved before-images,
including existing dirty work and all ADR-060 artifacts, plus all 39 source-lock
entries. Generated bindings, old observers/models/recordings and prior verifier
sources stay byte-matched. Cargo adds only this verification bridge; existing
package entries and all production dependencies remain unchanged. No unsafe
code, alternate evaluator or production crate was added.

Reproduce with `python rust/instruction-expression-unit/verify.py` using the
isolated Python 3.14.6 setup in the checkpoint. Parts are `workspace`, `retained`,
`unit`, `gates`, `bench` and `report`. Build before loading Windows DLLs, keep
phases in separate processes and use this checkpoint's preservation boundary.
Do not rewrite older verifiers to accept later production/documentation edits.

Stop at this implementation checkpoint. No source activation or next unit was
performed. Memory expression creation and wrapper dispatch remain together as
a later unit. Segment arithmetic, simplification/other symbolic callbacks,
callback-list/lifecycle changes during dispatch, ARM instruction execution/IR,
solver and LLVM decisions remain separate. Native optimized-null dereferences,
empty-vector-tail undefined behavior, ID wraparound, inconsistent private state
and allocator-dependent pointer tie order remain excluded. Rust ownership
misuse and empty attachment tails return errors rather than panic.

The following ADR-060 notes record the preceding frozen planning checkpoint.

ADR-060 completes the next native planning checkpoint after ADR-059, claim
`codex-instruction-expression-plan-2026-11-23` (2026-11-23).
[Concrete single-unit plan](instruction-expression-plan.md) |
[Validation](instruction-expression-planning/validation.json) |
[Research](research/instruction-write-contracts.md).

The proposed unit extends the existing binding-free registry and ARM Context
with direct register/volatile creation and live-ID instruction attachment.
Production implementation and bridge generation await approval of this plan.
Use canonical CPU parent metadata, ID-based flags and native fixed byte/word
placement; the current generic insertion helper differs for public custom
operands. Preserve zero-extension on assignment and existing preservation on
symbolization. Raw CPU synchronization must dispatch callbacks without the
ordinary Context setter's concretization. Callbacks can alter ownership,
variables, instruction metadata and taint; publish effects/attachments only
at their native stages, retain partial failures, and return the actual vector
tail. New Context/scoped-view methods use a standard shared instruction target
with no instruction/registry/CPU borrow held across callbacks.

Two separate source-pinned observers check 784 scenarios ten times identically.
There are 1,010 frozen inputs, 23,653 independent invariant assertions,
8,274 semantic observation rows and 6,018 exact printer rows per pass. The
supplement preserves all initial evidence and checks custom operand rules,
zero-width volatile roots, late metadata, independent taint and same-owner
mutation through duplicate vector slots. See the plan for the finite model's
precise limits. No new Rust diff, gate or benchmark is claimed.

All 32 retained adapters freshly match 40,479 cases in native code and rebuilt
Rust. Workspace format, locked offline all-target check, Clippy with warnings
denied, 623 tests, debug modules and release compilation pass. The baseline
preserves 2,400 prior files, three exact documentation before-images and all
39 source-lock entries, including existing dirty ADR-055/057/059 work.
Production Rust, manifests, lockfile and all earlier evidence remain unchanged.
[The current measured map](instruction-expression-planning/PORT_MAP.md) uses
verified historical diff receipts for byte-matched current ports; native/Rust
replay is fresh. This is adapter coverage, not complete public API coverage.

Reproduce with `python rust/instruction-expression-planning/verify.py` using
the isolated Python 3.14.6 PATH setup in the plan. First build both observers
with `build.py` and `build_supplement.py`. Parts are `native`, `supplemental`,
`workspace`, `retained`, `map` and `report`. Builds precede DLL loading in
separate processes. Historical verifiers retain their preservation boundaries;
do not rewrite them for new documentation or a later implementation. Preserve
the initial and supplemental observers/recordings separately. After approval,
copy the combined candidate facade, adjusting only its relative initial-adapter
and build paths, and record all frozen inputs before production edits.

Stop at this concrete planning checkpoint for approval of this unit under
rust-anything. Memory expression creation and wrapper dispatch stay together
as a later unit; segment address arithmetic, simplification/other symbolic
callbacks, callback-list/lifecycle mutation and ARM instruction execution/IR
remain separate. Native null-optimized-root and empty-vector-tail undefined
behavior is excluded. ADR-029 still excludes allocator-dependent pointer tie
order. Solver and LLVM decisions remain open. Load rust-anything on continuation.

The following ADR-059 notes describe the preceding implementation checkpoint.

ADR-059 completes the user-approved instruction-aware ARM operand AST read
unit, claim `codex-instruction-read-2026-11-23` (2026-11-23).
[Implementation](instruction-read-unit/CHECKPOINT.md) |
[Validation](instruction-read-unit/validation.json) |
[Preservation audit](instruction-read-integration/AUDIT.md) |
[Research](research/instruction-read-contracts.md).

Production behavior extends the existing binding-free registry, Context and
scoped callback view. `memory_ast_from_value` receives pre-callback address/size,
current operand/LEA and already-read concrete value separately. Context reads
physical memory once before borrowing the registry. Mutable direct/wrapper
paths preserve refresh on success and error. Memory reads publish the load
before valid segment/base/index reads; later failures retain earlier inputs.
A refresh failure instead publishes nothing and keeps both read kinds suppressed.
Decorator count/carry reads stay outside the instruction inputs, foreign IDs
are skipped only by implicit reads, and missing LEAs stay missing.

The bridge matches all 1,514 pre-implementation native cases, including every
1,303 frozen planned input. Both unchanged observers check 1,124 scenarios
ten times identically. Independent models recompute 6,263 semantic rows/pass
and preserve 3,366 exact three-printer rows. Four shadow modes each match all
1,514 calls with zero mismatches. The new and all 31 retained gates pass 12/12;
all 38,965 retained native/Rust cases match. Workspace formatting, locked
offline check, Clippy with warnings denied, 623 tests, debug-module builds
and release compilation pass. The fixture/bridge benchmark is 203.48 us
native versus 76.70 us Rust, 2.65x; it does not measure ARM execution.

The baseline preserves 2,314 prior files and eight exact approved before-images,
including existing dirty ADR-055/057 work and all ADR-058 planning evidence,
plus all 39 source-lock entries. Only the new characterization bridge is added
to the workspace lockfile. No new production dependency or unsafe code is used.
[The measured map](instruction-read-integration/PORT_MAP.md) has 32 adapter ports
and 40,479 cases; this is adapter coverage, not complete public API coverage.

Reproduce with `python rust/instruction-read-unit/verify.py` using the isolated
Python 3.14.6 PATH setup in the checkpoint. Parts are `workspace`, `retained`,
`unit`, `gates`, `bench` and `report`. Builds precede DLL loading in separate
processes. The verifier reuses the audited scoped gate executable, checks its
fingerprint, preserves historical line endings and only rebinds obsolete binary
pins in process-local replay modules. Old verifiers retain historical boundaries;
do not rewrite them for this delta. The ADR-058 plan and both native fixtures
remain frozen.

Stop at this implementation checkpoint. Source activation and the next unit
require the user's go-ahead under rust-anything. Segment LEA arithmetic,
instruction execution/IR, creation/write-effect overloads, other symbolic
callbacks, simplification and callback-list/lifecycle mutation remain separate.
ADR-029 still excludes allocator-dependent pointer tie order. Solver and LLVM
decisions remain open. Load rust-anything on continuation.

The following ADR-058 notes describe the preceding native planning checkpoint.

ADR-058 completes native planning for instruction-aware ARM operand AST
reads, claim `codex-instruction-read-plan-2026-11-23`.
[Concrete single-unit plan](instruction-read-plan.md) |
[Validation](instruction-read-planning/validation.json) |
[Research](research/instruction-read-contracts.md).

The user requested continuation after ADR-057. The next unit reuses the
existing binding-free registry, Context, graph and instruction effect sets.
Implementation has not started: review the concrete plan before generating
a bridge or changing production Rust. No new gate or benchmark is claimed.

Preserve the pre-callback memory address/size separately from the refreshed
operand/LEA and already-read concrete value. Old byte/aligned owners can
combine with new physical bytes. Publish a load before implicit segment,
base and index reads; retain partial effects on later failures. A failed
LEA refresh instead publishes no load and leaves both read kinds suppressed.
Foreign architecture IDs are skipped only by implicit reads. A missing LEA
is not initialized by a memory AST read. Extra decorator count/carry reads
do not independently become instruction inputs.

The two source-pinned native fixtures check 1,124 scenarios ten times each,
plus four valid transport variants and 175 malformed requests: 1,303 frozen
inputs. Independent models check 6,263 semantic rows per pass and preserve
3,366 three-printer rows. The supplement covers mixed old/new bytes,
prepopulated effects, returned-node membership and refresh failures without
changing the initial evidence. Copy the combined `candidate/instruction_read.py`
facade after approval, adjusting only its native-build path. Preserve the
initial observer and recording separately from the supplement.

All 31 retained adapters freshly match all 38,965 cases in native and Rust.
Workspace formatting, locked offline check, Clippy with warnings denied,
614 tests, debug-module builds and release compilation pass. The baseline
preserves 2,284 prior files and three documentation before-images, including
the dirty ADR-055/057 work, plus all 39 source-lock entries. The
[current measured adapter map](instruction-read-planning/PORT_MAP.md) has no
changed upstream adapter; it is not complete public API coverage.

Use `python rust/instruction-read-planning/verify.py` with the isolated Python
3.14.6 PATH setup in the plan. Parts are `native`, `supplemental`, `workspace`,
`retained` and `report`. The historical implementation verifiers retain their
own preservation boundaries and must not be rewritten to accept this planning
documentation. See the new validation report for fresh workspace, retained
replay, measured map and preservation results.

Stop at this planning checkpoint for approval of the concrete unit.
Segment LEA arithmetic, instruction execution/IR, creation/write-effect
overloads, other symbolic callbacks and simplification remain separate.
Solver and LLVM decisions remain open. Load rust-anything on continuation.

The following ADR-057 notes describe the preceding implementation checkpoint.

ADR-057 completes the approved decorated ARM operand AST unit, claim
`codex-operand-ast-2026-11-23`. The user explicitly authorized implementation
of the ADR-056 concrete plan. [Implementation](operand-ast-unit/CHECKPOINT.md) |
[Validation](operand-ast-unit/validation.json) |
[Preservation audit](operand-ast-integration/AUDIT.md) |
[Research](research/operand-ast-contracts.md).

Production behavior lives in the existing binding-free registry and Context.
`register_ast_from_value` is the raw source projection;
`decorate_register_ast_with_reader` applies extension > shift > vector
precedence after it completes. `ArmContext::{register_ast, immediate_ast}`
and the scoped callback view finish concrete callbacks and source-owner
lookup before additional count/carry reads. No registry borrow crosses a
callback. LEA base/index reads use this common decorated path, retaining
ADR-055 force behavior and publication only after complete success.

Register counts use their low eight bits and preserve width errors. RRX
reads pinned ARM32 carry separately and fails natively on AArch64. ROR
freezes the evaluated count unless SYMBOLIZE_INDEX_ROTATION expands it.
Extension uses the stored amount, and vector extraction retains the native
VAS table (including 1Q=8 bytes) and unsigned index arithmetic. Physical
source writes cannot alter an already-built constant; retained references
still observe variable updates. Callback failures leave read suppression set.

The new bridge exactly matches all 4,917 cases recorded before production
edits. The 4,744 native scenarios and four valid transport variants, plus
169 malformed requests, still repeat ten times identically. Independent
integer/state expectations check 6,933 semantic rows per pass and preserve
13,656 exact three-printer rows. Nonzero decoded fixtures remain helper
contracts, not instruction execution. Both frozen native DLLs are unchanged.
Four shadow modes each match all 4,917 calls with zero mismatches. The new
and thirty retained gates all pass 12/12; all 34,048 retained cases freshly
match in native and Rust. Workspace fmt, locked offline check, Clippy with
warnings denied, 614 tests, debug module builds and release compilation pass.
The benchmark is 173.93 us native versus 21.07 us Rust, 8.26x including the
bridge, JSON, setup and printing; it does not measure instruction execution.

The baseline preserves 2,201 prior files, eight exact approved before-images
and all 39 source-lock entries, including the preexisting dirty ADR-055 work.
Generated wrappers and every old recording stay intact. The only post-record
manifest addition lists the adapter and both native fixtures for source-size
accounting with the already audited scoped gate tool. Historical gate copies
preserve recorded LF/CRLF distinctions and rebind relocated roots in memory.
The [current measured map](operand-ast-integration/PORT_MAP.md) covers 31
adapters and 38,965 cases; this is adapter coverage, not complete public API.

Use `python rust/operand-ast-unit/verify.py` with the isolated Python 3.14.6
PATH setup from the implementation checkpoint. Parts are `workspace`,
`retained`, `unit`, `gates`, `bench`, and `report`. The full run uses separate
processes and compiles before loading retained Windows DLLs. Old verifiers
retain their historical production-preservation boundaries and must not be
rewritten to accept this delta. The ADR-056 plan and native evidence remain
frozen; use the new verifier for current production checks.

Stop at this implementation checkpoint and wait for the next unit instruction.
Segments, instruction read-effect overloads, other symbolic-operation callbacks,
simplification, callback-list/lifecycle mutation and ARM execution remain
separate contracts. Invalid enum casts and consuming metadata after a caught
setter failure are outside this bounded domain. Solver and LLVM decisions
remain open. Load rust-anything on continuation.

The following ADR-055 notes describe the previous implementation checkpoint.

ADR-055 implements the approved Context LEA initialization and memory-read
callback refresh unit, claim `codex-context-lea-2026-11-23`.
[Implementation](context-lea-unit/README.md) |
[Validation](context-lea-unit/validation.json) |
[Preservation audit](context-lea-integration/README.md) |
[Semantic research](research/context-lea-contracts.md)

The existing Context preserves the ignored native `force` parameter:
both declarations default true, so Context and post-memory-hook refresh
replace the physical address. Explicit engine false preserves a nonzero
address. Build each register AST immediately after its own callback-enabled
read. Refresh after each successful memory hook, while memory suppression
is active; a register-hook failure leaves both kinds suppressed and retains
the old LEA/address. The mutable read entry point exposes operand mutation.

The new PyO3 observer matches 471 cases recorded before production edits,
including all 260 frozen inputs. The independent native expectations still
run ten times per request. Four shadow modes each pass 471 cases with zero
mismatches. All 29 retained adapters replay 33,577 exact cases in native and
freshly built Rust; all thirty gates pass 12/12. Three typed integration tests
exercise both actual ARM CPUs. The production implementation remains in the
existing binding-free Context and registry, with no new production dependency.
Workspace formatting, locked offline check, Clippy, 604 tests and release
compilation pass. The observer benchmark is 81.26 us native versus 7.39 us
Rust, 10.99x including the bridge, Python, JSON and fixture setup. It does
not measure ARM instruction execution or typed LEA construction alone.

Use `python rust/context-lea-unit/verify.py` after setting the isolated Python
runtime on PATH as described in the implementation README. The verifier
supports individual parts. Historical verifiers retain their old production
baseline and should not be changed to accept this implementation's delta.
ADR-057 above adds decorated operand helpers to this historical boundary.
Segments, other symbolic callbacks, simplification and ARM instruction
execution remain separate contracts.

This machine uses an isolated Python 3.14.6 runtime under the new planner's
ignored `native-build/` folder. Python 3.12 differs on retained fromhex error
messages. The sibling Triton is now at `3f8f04dc`; keep it untouched and use
`rust/oracle-native/triton-pinned` at the original `0ff03150` commit.
`context-lea-planning/rebuild.py --retained` rebuilds the oracle and all native
observers. Its LF fixture mirrors preserve original generator hash checks.
The verifier rebinds old binary hash literals only in process-local copies,
after checking the source pin and recording the rebuilt DLL fingerprint.
Historical files, expected outputs and source assertions stay intact.
`context-lea-integration/PORT_MAP.md` and `port-map.json` retain the historical
thirty-adapter, 34,048-case checkpoint. The current map is linked above. The root `PORT_MAP.md`
retains historical absolute paths. Rebuild the scoped gate tool with
`python rust/context-lea-integration/prepare_tool.py`; it preserves all checks
and records its source patch and current executable fingerprint.

ADR-053 implements the approved Context unit for ARM32 and AArch64.
`ArmContext` owns the actual CPU, AST, symbolic registry, taint, shared modes
and four typed callback lists. Callbacks can reenter through a scoped view.
An error leaves only the active callback kind suppressed. Keep physical
writes and symbolic sync as separate passes, since their failure points
leave different state behind.
[Implementation](context-callback-unit/README.md) |
[Validation](context-callback-unit/validation.json)

The unit matches all 453 cases, including 242 frozen cases. The pinned gate
passes 12 checks, and four shadow modes match 453 cases each. All 28 retained
adapters replay 33,124/33,124 cases in native and rebuilt Rust. Use
`python rust/context-callback-unit/verify.py` to reproduce the checkpoint.

ADR-052 completes native planning for ARM32/AArch64 Context lifecycle and
direct concrete callbacks. The proposed `ArmContext` owns the existing CPU,
AST, registry, modes and taint state. The concrete boundary includes
callback ordering, removal, reentry and errors. Array concretization can
dispatch a read callback after a write with `callbacks=false`. Preserve the
distinct physical and symbolic effects of errors in the write and sync passes.
[Plan](context-callback-plan.md) |
[Native validation](context-callback-planning/validation.json)

The observer covers 210 native scenarios and 32 malformed inputs, each
reproduced ten times, with 2,082 ordered observation rows checked per pass.
All 28 retained adapters replay 33,124 exact cases in native and Rust.
ADR-053 implements the approved unit. ARM instruction execution, symbolic
simplification and LEA refresh remain separate contracts.

ADR-051 implements the approved ARM32/AArch64 TaintEngine copy/assignment
unit (2026-11-22), claim `codex-taint-engine-copy-2026-11-22`. The user's
"是" approved ADR-050 and this single implementation unit.
[Implementation](taint-engine-copy-unit/README.md) |
[Validation](taint-engine-copy-unit/validation.json) |
[Preservation audit](taint-engine-copy-integration/README.md)

The existing binding-free `TaintEngine` implements `Clone` and `assign_from`.
Both copy independent sets and share source modes. The caller supplies the
source symbolic registry after either operation, the source CPU after
construction and the receiving CPU after assignment. Cross-architecture
enumeration preserves the receiving CPU's native error; both physical CPU
states remain unchanged. Propagation follows current source byte owners
without updating old replaced handles or the destination registry.

The bridge matches 416/416 cases recorded before implementation, including
all 205 ADR-050 inputs. All 27 retained adapters freshly match 32,708/32,708
cases in native and Rust replay. Twenty-one affected gates pass 12/12, and
four shadow modes match 416 calls each with zero mismatches. Six new typed
tests use both actual CPUs; two adapter tests cover the transport and cross
assignment. All 1,747 baseline files outside eight approved paths, their
before-images, frozen plans, recordings and 39 source-lock entries are intact.

Locked offline workspace fmt/check/Clippy, all 597 tests and release build
pass. The bridge/JSON/fixture benchmark measures 268.81 us native versus
68.45 us Rust per scenario, 3.93x. It does not establish typed-core copying
or ARM instruction execution performance.

Use `python rust/taint-engine-copy-unit/verify.py` for this checkpoint.
ADR-050's original planner checks its frozen preimplementation baseline
and rejects the authorized delta. Stop here before starting another unit.
Context callback reentry/lifecycle and ARM instruction execution remain
separate contracts; no new Context ownership model is introduced here.

Historical ADR-050 completes native planning for the next single unit: ARM32/AArch64
TaintEngine copy construction and dependency assignment, claim
`codex-taint-engine-copy-plan-2026-11-22`.
[Proposed implementation](taint-engine-copy-plan.md) |
[Native checkpoint](taint-engine-copy-planning/README.md) |
[Validation](taint-engine-copy-planning/validation.json)

The 180 scenarios each run ten times identically, with 1,500 observation rows
and 13,564 independent assertions per pass; 25 invalid requests are stable.
All 27 retained adapters freshly match 32,708 native and Rust cases. Preserve
the critical distinction: construction uses the source CPU, while assignment
retains the destination CPU but adopts the source symbolic registry and modes.
Cross-architecture enumeration therefore preserves the destination CPU error.
The existing core's explicit CPU/registry arguments can represent that policy
without raw pointers or a new Context. No production Rust or bridge changed.

The historical planning verifier is
`python rust/taint-engine-copy-planning/verify.py`. The user subsequently
approved this unit, implemented under ADR-051 above. Context callback reentry
and ARM instruction execution remain subsequent contracts. The historical
ADR-049 result follows.

ADR-049 implements the approved direct TaintEngine unit for ARM32 and
AArch64, claim `codex-taint-engine-2026-11-22`. The binding-free API shares
the symbolic registry's modes and updates the current byte expression
handles. Preserve the distinct effects on byte membership, expression
flags and operation return values.
[Implementation](taint-engine-unit/README.md) ·
[Validation](taint-engine-unit/validation.json)

The bridge matches 674/674 cases, including the 463 native inputs from
ADR-048. All 32,034 retained cases match in both languages. Twenty gates
pass and four shadow modes report zero mismatches. Locked workspace
checks, 589 tests and release build pass. The bridge benchmark measures
2.60×.

Use `python rust/taint-engine-unit/verify.py` for this checkpoint. The
ADR-048 verifier checks the historical planning baseline. TaintEngine copy
and dependency ownership, Context callbacks and ARM instruction execution
remain separate units.

Historical ADR-048 completes native planning for the first direct ARM32/AArch64 taint
unit, claim `codex-taint-engine-plan-2026-11-22`.
[Proposed implementation](taint-engine-plan.md) ·
[Native observer and reproduction](taint-engine-planning/README.md) ·
[Validation](taint-engine-planning/validation.json)

442 native scenarios run ten times with identical output, and 21 malformed
requests have stable responses. All 26 retained adapters match 32,034 cases
in both native and Rust replay. The proposed engine shares modes with
`SymbolicRegistry` and operates on existing byte expression handles.
Preserve the source/destination width distinction, live reads across overlap,
and separate semantics for raw byte flags and expression flags.

ADR-049 implements the approved proposal. The original planning artifact
and its 463 frozen inputs remain available for reproduction.

Historical ADR-047 completes the approved ARM32/AArch64 SymbolicEngine memory-area unit
(2026-11-22), claim `codex-symbolic-memory-area-2026-11-22`. The user's "開始"
approved ADR-046 and this single implementation unit.
[Implementation](symbolic-memory-area-unit/README.md) |
[Validation](symbolic-memory-area-unit/validation.json) |
[Preservation audit](symbolic-memory-area-integration/README.md)

The existing binding-free `SymbolicRegistry` now provides
`symbolize_memory_area`, `symbolic_memory_area_value`,
`is_memory_range_symbolized`, `concretize_memory_byte_with_array` and
`concretize_memory_with_array`. Area lengths are native usize, range queries
use u32, and byte addresses wrap over u64. Each symbolized byte receives a
fresh independent variable. Empty operations allocate no root or IDs. The
explicit false flag erases byte owners without CPU reads or array-root stores;
existing concretization methods delegate with true. Preserve native aligned
cache behavior, array STORE histories, mode transitions and first-error order.
Production shares the existing graph, modes and explicit CPU ownership.

The adapter matches 493/493 cases. The initial 483 cases remain byte-identical;
ten additional native cases were recorded before fixing the verification
adapter's JSON integer `-0` handling. Floating zero remains invalid for unsigned
fields. All 25 retained adapters freshly replay 31,541/31,541 native and Rust
cases, nineteen affected gates pass 12/12, and four shadow modes pass 493 calls
each with zero mismatches. Seven typed-core tests exercise both real CPUs,
257-byte ranges, deep array histories and instrumented MemoryState failures.
Locked workspace fmt/check/clippy/tests/release all pass with 585 tests.
The latest adapter benchmark is 835.11 us native versus 703.33 us Rust, 1.19x;
the initial 483-case run was 0.98x. These bridge/serialization-inclusive
measurements do not establish a stable typed-core or ARM execution speedup.
All 1,604 baseline files outside eight approved paths and 39 source-lock
entries retain their hashes; native source, binaries and frozen plans remain
unchanged.

Stop at this implementation checkpoint. Taint, callbacks/reentry and ARM
instruction execution remain separate units; solver and LLVM capabilities
still need their own decisions. Do not start another unit without the user's
go-ahead. Use `python rust/symbolic-memory-area-unit/verify.py` for this
checkpoint. ADR-046's frozen planner checks its preimplementation baseline and
will reject the authorized production delta. The older checkpoints below
describe their state at the time; their pending-approval statements have been
superseded where a later ADR implements them.

Historical ADR-046 planning checkpoint (2026-11-22), claim
`codex-symbolic-memory-area-plan-2026-11-22`.
[Proposed unit](symbolic-memory-area-plan.md) |
[Native evidence](symbolic-memory-area-planning/README.md) |
[Validation](symbolic-memory-area-planning/validation.json)

The proposal adds native area symbolization, symbolic area reads and arbitrary
u32-length range queries to the existing registry, and exposes the native
array-store flag for byte/access concretization. The 250 native scenarios
each run ten times identically: 1,210 observation rows and 11,810 independent
assertions per pass, plus 22 invalid requests. Both ARM CPUs, five mode
settings, empty/non-access lengths and wrapped u64 origins are covered.
All 25 retained adapters freshly replay 31,541/31,541 native and Rust cases;
1,590 preexisting artifacts and all 39 source-lock entries remain unchanged.

No Rust implementation or bridge has started for ADR-046. Obtain approval of
the concrete plan and first implementation unit before bridge/record or
production edits, as required by rust-anything. Preserve ascending per-byte
allocation, one variable per byte, aligned one-byte owners, full u64 origins,
GPR-width array indexes, retained old reads and the distinction between byte
map symbolization and array history. Empty operations allocate nothing;
`array=false` clears byte owners without importing concrete bytes into the
array. The adapter's 129-byte limit is a fixture limit only. Taint, callbacks
and instruction execution remain later units.

ADR-045 completes the approved ARM32/AArch64 SymbolicEngine copy/assignment
unit (2026-11-22), claim `codex-symbolic-engine-copy-2026-11-22`.
[Implementation](symbolic-engine-copy-unit/README.md) |
[Validation](symbolic-engine-copy-unit/validation.json) |
[Preservation audit](symbolic-engine-copy-integration/README.md)

`SymbolicRegistry::clone()` copies the current array root; `assign_from()`
retains the receiving root while adopting source counters, registries,
register/byte/aligned owners, paths, modes and context. The dispatcher uses
explicit assignment and aliases the source CPU owner. The typed core keeps
ADR-034's explicit CPU arguments. Pass the source CPU after assignment.
The shared global register capacity is corrected from 1,349 to the native
1,436; this adds no non-ARM register access or execution.

The new adapter matches 254/254 cases recorded before implementation. All
24 retained adapters freshly match 31,287/31,287 native and Rust cases;
all 25 reference-adapter gates pass 12/12. Four shadow modes pass with zero
mismatches. Locked workspace fmt/check/clippy/tests/release pass with 575
tests. Eight typed-core tests cover both CPUs and over-20,000-level histories
on a 256 KiB stack; the register-observer dispatcher alias test also passes.
The bridge-inclusive benchmark is 34.74 us native versus 17.35 us Rust, 2.00x.
All 1,563 baseline files outside the ten approved paths remain unchanged,
as do prior recordings, generated wrappers and 39 source-lock entries.

Stop at this implementation checkpoint. Remaining memory-area overloads,
taint, callbacks and instruction execution require separate characterization
and approval. Cross-architecture assignment with a populated old array stays
outside this bounded unit. Load rust-anything before the next unit.

ADR-044's frozen [native evidence](symbolic-engine-copy-planning/README.md)
and [plan](symbolic-engine-copy-plan.md) remain historical. Its verifier checks
the preimplementation baseline and will reject the authorized delta. Use
`python rust/symbolic-engine-copy-unit/verify.py` for the current checkpoint.

ADR-043 completes the approved ARM32/AArch64 register expression removal
(2026-11-22), claim `codex-symbolic-register-removal-2026-11-22`. The new
adapter matches 224/224 cases; 23 retained adapters match 31,063/31,063 cases;
16 affected gates and all four shadow modes pass. Locked workspace
fmt/check/clippy/tests/release pass with 555 tests. The benchmark measures
6.14x including observation transport.
[Implementation](symbolic-register-removal-unit/README.md) ·
[Validation](symbolic-register-removal-unit/validation.json) ·
[Native plan](symbolic-register-removal-plan.md)

ADR-041's memory-removal unit is complete: 246/246 new cases and 30,817/30,817
retained cases, with the typed API on the shared `SymbolicRegistry`.
[Implementation](symbolic-memory-removal-unit/README.md) 路
[Validation](symbolic-memory-removal-unit/validation.json)

Engine copy and assignment, remaining native memory-area overloads, taint and
callbacks remain separate units. Load rust-anything when resuming the port.

ADR-041 completes memory expression removal on ARM32 and AArch64
(2026-11-22), claim `codex-symbolic-memory-removal-2026-11-22`.
The new adapter matches 246/246 cases and the 22 retained adapters match
30,817/30,817 cases. The typed API is available on the shared
`SymbolicRegistry`.
[Implementation](symbolic-memory-removal-unit/README.md) ·
[Validation](symbolic-memory-removal-unit/validation.json) ·
[ADR-040 native evidence](symbolic-memory-removal-planning/README.md)

Engine copy and assignment, and native memory-area overloads remain separate
units. Load rust-anything before starting the next unit.

ADR-039 is complete (2026-11-22), claim
`codex-symbolic-address-2026-11-22`. The implementation checkpoint is
[symbolic-address-integration/README.md](symbolic-address-integration/README.md),
with command results in [validation.json](symbolic-address-integration/validation.json).
The new adapter matches 219/219 cases; all 20 retained adapters match
30,221/30,221 cases; eighteen gates pass 12/12; and all four shadow modes
replay 219/219 with zero mismatches.

The shared registry now constructs direct ARM32/AArch64 LEA ASTs from
base/index/scale/displacement, retains the optional `MemoryAccess` LEA node,
sets the concrete address from its initial evaluation, and uses that node for
fixed-address `MEMORY_ARRAY` reads. Later symbolic register updates change the
retained LEA value and concrete parent register state; they do not implicitly
recalculate the stored numeric address. `SYMBOLIZE_LOAD` controls whether the
array index remains symbolic. The typed ARM32/AArch64 tests pass;
the bridge benchmark is about 14,637 ns native versus 6,472 ns Rust per case
(2.26x, including observation transport).

The implementation boundary excludes decoder-specific decorators, segment or
PC-relative addressing, symbolic stores, writeback, implicit instruction
effects, `ONLY_ON_SYMBOLIZED`, instruction dispatch, engine copy/removal, area
overloads, taint and callbacks. Load the rust-anything skill before starting a
later unit; do not infer whole-library equivalence from this checkpoint.

ADR-038 completed the user-approved fixed-address `MEMORY_ARRAY` unit
(2026-11-22), claim `codex-symbolic-array-memory-2026-11-22`.
[Implementation checkpoint](symbolic-array-memory-integration/README.md)
and [validation](symbolic-array-memory-integration/validation.json) are the
historical result.

The ADR-038 facade matches 377/377 recorded cases. Its twenty retained Rust
adapters were rebuilt and match 30,221/30,221 cases. Seventeen directly affected
gates pass all twelve checks. Four shadow modes replay 377 cases each, with
zero mismatches. Locked workspace fmt/check/clippy/tests/release pass, including
549 workspace tests and twelve isolated core tests. The standalone consumer
passes two tests and both real CPU targets' over-20,000-level STORE/REFERENCE
histories, retained reads, traversal, unrolling, printers and release on 256 KiB.
The bridge benchmark measures 421.73 us native versus 320.85 us Rust per case,
1.31x; no typed-core or ARM execution speedup is inferred.

The shared registry owns the lazy array and reuses both CPUs' concrete storage.
`MemoryState` now requires `gpr_bit_size()`. Memory AST/value reads need mutable
registry access; concretization receives the actual CPU and returns `Result`.
Area writes return `Result` too. All old call sites are adapted. Preserve the
32-bit ARM32 indexes versus u64 addresses/origins, retained snapshots, live
variable/concrete/array divergence, stale aligned owners and mixed-mode errors.
CONCAT's array rejection and Pcode's `Memory` reference label are also fixed.

Use the source-built tool fingerprint in `symbolic-array-memory-integration/tool.json`
for retained native `size_sources` gates. The stock CLI failure is preserved;
no check is waived. The AST core has no Python/JSON/oracle dependency. The CPU
cores retain their preexisting JSON decoder and Capstone dependencies; the
standalone memory caller uses neither JSON observations nor an oracle.

The historical [ADR-037 native evidence](symbolic-array-memory-planning/README.md)
and all old recordings/generated files remain unchanged. Its verifier checks
a pre-implementation baseline and will reject the authorized production delta;
use `symbolic-array-memory-integration/verify.py` for the current checkpoint.
The new baseline/ZIP and approved patch preserve the before/after audit.
ADR-039 now covers direct effective-address construction and symbolic array
indexes; symbolic-index instruction effects, memory copy/removal, remaining
native area overloads, taint and callbacks stay open.

ADR-036 completes the approved ARM32 and AArch64 byte-backed symbolic memory
unit and its `ALIGNED_MEMORY` cache. The binding-free AST core uses both CPUs'
existing concrete storage through `MemoryState`. The new PyO3 adapter matches
444/444 recorded cases and passes the 12-check gate. All four shadow modes
match. Fifteen retained adapters match all 17,454 cases and the locked
workspace checks pass. The adapter map now shows 20 of 20 recorded units ported.
[Implementation checkpoint](symbolic-memory-unit/README.md)
· [Validation](symbolic-memory-unit/validation.json)
· [Adapter map](PORT_MAP.md)

The approved byte-memory boundary and native planning evidence are recorded
under ADR-035.
[Plan](symbolic-memory-plan.md)
· [Native validation](symbolic-memory-planning/validation.json)

ADR-034 completes the approved ARM32/AArch64 SymbolicEngine register-state
unit on the shared AST (2026-11-22). The registry now owns the symbolic parent
register table, alias projection, register AST construction, symbolization,
assignment metadata, concrete synchronization and concretization.

The `symbolic-register-unit` adapter passes 217/217 recorded cases and its
12/12 gate. Shadow replay passes in all four modes with zero mismatches; the
bridge benchmark is 3.03x. The binding-free consumer exercises AArch64 scalar
and vector aliases plus ARM32 state. The existing AST foundation adapter still
matches 879/879 cases. [Implementation checkpoint](symbolic-register-unit/README.md)
· [Validation](symbolic-register-unit/validation.json)
· [Adapter map](PORT_MAP.md)

Workspace check, Clippy with warnings denied, tests, and release build pass after
isolating the CPU-backed register observer feature.

[Project map](MAP.md) · [Decisions](DECISIONS.md)
