# Triton Rust port map

## Current scope and maintained contract inventory

Claim `codex-migration-audit-r14-r15-2026-11-28` is locally complete under ADR-147.
The user authorized the remaining audit work. The [plan](migration-audit-r14-r15-plan.md)
and [checkpoint](migration-audit-r14-r15/CHECKPOINT.md) distinguish current local
acceptance from Linux/macOS CI execution still pending.
The [local acceptance](migration-audit-r14-r15/validation.json) passes 1,448
workspace tests, eight backend combinations, reviewed LLVM gate/exact replay,
and default/all-backend isolated SDK runtime checks. R14 remains open for
actual external runner/deployment evidence; no next implementation is claimed.

The current public capability and delivery scope is maintained in
[R15 contracts](migration-audit-r14-r15/contracts.md), with
[machine-readable classifications](migration-audit-r14-r15/contracts.json).
Every original public include file has an explicit delivered, excluded or
native-support disposition; source fingerprints detect production API/source
drift. Inventory counts are separate from callable API and behavioral coverage.
The earlier plans and continuation notes below retain their historical meaning.

## Latest checkpoint: Migration audit R11–R13 (2026-11-28)

Claim `codex-migration-audit-r11-r13-2026-11-28` is complete. R11 executed all
79 libc symbols, R12's complete 11-row performance suite is at least native
speed, and R13's unified Rust source SDK passed isolated installation and all
backend feature checks. The source-bound result is [validation.json](migration-audit-r11-r13/validation.json); initial receipts remain historical under
`migration-audit-r11-r13/rounds/initial`. Current reference checkout is
`D:\Github\Triton`; R14/R15 remain outside this claim.

## Latest checkpoint: Migration audit R04–R10 (ADR-145, 2026-11-27)

The authorized [audit wave](migration-audit-r4-r10-plan.md) is complete. Claim
`codex-migration-audit-r4-r10-2026-11-27` is closed; no next module is claimed.
See [checkpoint](migration-audit-r4-r10/CHECKPOINT.md),
[contracts](migration-audit-r4-r10/CONTRACTS.md) and
[validation](migration-audit-r4-r10/validation.json). R05 remains delivered under
ADR-143; all earlier work and historical recordings are preserved.

Public AST graph APIs, actual Capstone 5.0.7 source alignment, exceptional
callback/mixed-architecture ownership evidence, typed native-slot container
operations and arbitrary-byte metadata APIs are delivered. Final target
acceptance covers 96 adapters and 395,820 case replays, including 10,304 new
cases. The 168 previously authorized MOV corrections retain separate repeated
current-native proof. Twenty affected adapters pass 244 gate checks across
38,188 cases. Workspace fmt/check/Clippy, 1,423 tests, Debug/Release builds,
eight backend configurations and public Solver converter tests pass.

Safe callback/donor/retired-engine ownership policies, raw Vec operations and
cross-process pointer order retain explicit boundaries. The low-level AST
fixture is about 32% slower. New source-aware gates retain strict v5 size-only
failures alongside their successful checks; no recording, tolerance or test
floor is weakened. Validation remains Windows x64 MSVC; no source activation
or original fallback is introduced. This wave stops at R10.

## Previous checkpoint: Complete ARM instruction-form compatibility (ADR-143, 2026-11-27)

The approved [module plan](arm-instruction-forms-plan.md) is complete. Claim
`codex-arm-instruction-forms-2026-11-27` is closed; no next module is claimed.
The [checkpoint](arm-instruction-forms-unit/CHECKPOINT.md),
[reviewed form manifest](arm-instruction-forms-integration/form-manifest.json)
and [validation](arm-instruction-forms-integration/validation.json) cover
175 AArch64 and 92 ARM32/Thumb native dispatch routes, defined prepared
aliases/errors and all owner/scoped instruction/block callers.

33,278 exact new cases, 14/14 gate, four clean shadow modes, 24 affected
retained gates and all eight LLVM/Z3/Bitwuzla configurations pass. Workspace
fmt/check/Clippy, 1,368 tests and Debug/Release builds pass. Independent
native/Rust replay totals 380,044 cases across 88 adapters, including all
346,766 retained cases. The 10,767-file baseline and every recording prefix
remain intact. Six unchanged original tests and 19 captured calls supplement
the source-derived forms and multi-instruction programs.

Native tracing proves both outcomes of all 278 instruction-dependent
predicates and hits 712/717 points. Six constructor guards are ownership
invariants; five defensive labels are unreachable or preempted, with explicit
source call-path dispositions. Coverage targets the pinned native semantics,
not the entire ARM ISA or arbitrary malformed C++ object graphs. Production
keeps the existing binding-free engines and has no Python/original fallback.
The complete bridge workload measures 618.503 microseconds native versus
394.970 microseconds Rust per call (1.566x); validation remains Windows-only.

## Current checkpoint: Complete LLVM conversion and simplification (ADR-142, 2026-11-27)

The approved [complete LLVM module](llvm-plan.md) is delivered: forward/reverse
converters, direct value/module APIs, persistent state, O3, stream/expression
exports and owner/scoped ARM Context integration. [Checkpoint](llvm-unit/CHECKPOINT.md),
[implementation/build contracts](research/llvm-implementation.md) and
[validation](llvm-integration/validation.json) retain the final evidence.

1,481 exact new cases, 282 direct API scenarios, three original enabled LLVM
tests, three ARM producer/consumer programs, 14/14 gate, four clean shadows
and eight affected gates pass. All eight LLVM/Z3/Bitwuzla combinations and
workspace fmt/check/Clippy, 1,363 tests and Debug/Release builds pass.
All 345,285 retained cases match; the final native/Rust replay totals
346,766 cases across 87 adapters with current source/recording/DLL pins.

The full bridge corpus measures 404.044 microseconds native versus 179.918
microseconds Rust per call (2.246x). LLVM 20.1.8 remains a native dependency;
Inkwell 0.11.0 links its dynamic C API. The `llvm` feature defaults off,
independent of SMT. Production uses no Python/original fallback. Native
undefined inputs, Windows-only validation and existing ISA/ownership limits
are documented in the checkpoint. Whole-library migration remains incomplete.
Claim `codex-llvm-2026-11-27` is closed; no next module is claimed.

## Previous checkpoint: Complete Synthesis (ADR-141, 2026-11-27)

The approved [Synthesis module](synthesis-plan.md) is delivered: direct engine,
result/entry types, all 760 original oracle samples, unary/binary/constant/opaque
and children passes, persistent substitution maps and owner/scoped ARM Context
integration. [Checkpoint](synthesis-unit/CHECKPOINT.md),
[contracts/build](research/synthesis-contracts.md) and
[validation](synthesis-integration/validation.json) retain the evidence.

All 1,068 new cases match; gate is 14/14, four shadow modes are clean, seven
affected gates and all four backend configurations pass. Workspace fmt/check/
Clippy, 1,357 tests and Debug/Release builds pass. All 85 retained adapters match
344,217 cases; the final native/Rust replay totals 345,285 across 86 adapters,
with unchanged source/recording/DLL fingerprints. Three actual ARM32/Thumb/
AArch64 producer-synthesis-consumer programs and live result-time checks pass.

The complete-case bridge benchmark is 3.355 ms native versus 3.422 ms Rust
(0.980x), approximately 2% slower. Warmed successful-path subsets measure
1.035–2.476x; these different workloads do not establish application performance.
Production has no Python/original fallback. Constant/opaque passes require Z3;
oracle/children passes also work without it. Native SMT dependencies and the
existing lifecycle/ISA boundaries remain. Whole-library migration is incomplete.
Claim `codex-synthesis-2026-11-27` is closed; no next module is claimed.

## Previous checkpoint: Complete Solver engine (ADR-140, 2026-11-27)

The approved [Solver module](solver-plan.md) is delivered under ADR-140 and
`codex-solver-2026-11-26`: safe Rust model/interface/engine ownership, both
Z3 and Bitwuzla conversions and queries, and ARM Context/lifecycle/scoped
callers. [Checkpoint](solver-unit/CHECKPOINT.md),
[contracts/build](research/solver-contracts.md) and
[validation](solver-integration/validation.json) retain the complete evidence.

All 6,026 new cases match; Solver gate is 14/14, four shadow modes are clean,
six retained gates pass, all four backend feature configurations pass,
and workspace fmt/check/Clippy, 1,347 tests and Debug/Release builds pass.
All 84 retained adapters match 338,191 cases; the final native/Rust replay
matches 344,217 cases across 85 adapters with current source/DLL seals.
The overall bridge benchmark is effectively similar (1.016x); warmed Z3
simplification samples are 1.84x slower. Native libraries remain pinned
dependencies; production has no Python/original Triton fallback.

The separate both-enabled Windows oracle preserves the historical disabled
oracle, source pins, recordings and receipts. Existing lifecycle/alias,
LLVM, x86 and release-target boundaries remain. Whole-library migration is
incomplete. This module claim is closed; no next module is claimed.

## Active delivery policy: Complete modules (ADR-137)

Future migration units are complete source modules, including related APIs,
internal functions, shared state, callers and required integration. Record
one module contract inventory and claim; finish its internal steps without
per-function or per-API delivery checkpoints. Run focused affected checks
during development and the required full regression and gates at the module
integration milestone. See [delivery-plan.md](delivery-plan.md),
[ADR-137](DECISIONS.md#adr-137-port-complete-modules-as-large-migration-units)
and [port rules](RULES.md).

ADR-138 completes the first whole-module delivery under this policy. Earlier
capability checkpoints and their measurements remain historical evidence.
The custom-semantics lifecycle suggestion was integrated into the complete
IR-builder module contract.

## Previous checkpoint: Complete ARM libc stubs (ADR-139)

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

## Previous checkpoint: Complete ARM IR-builder module (ADR-138)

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

[Checkpoint](ir-builder-unit/CHECKPOINT.md) | [Validation](ir-builder-integration/validation.json).

## Previous checkpoint: Explicit concrete callbacks (ADR-136)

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

[Checkpoint](explicit-callback-unit/CHECKPOINT.md) |
[Validation](explicit-callback-integration/validation.json).

## Previous checkpoint: Sparse memory images (ADR-135)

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

[Checkpoint](memory-image-unit/CHECKPOINT.md) |
[Validation](memory-image-integration/validation.json).

## Previous checkpoint: Context engine lifecycle (ADR-134)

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

[Checkpoint](engine-lifecycle-unit/CHECKPOINT.md) |
[Validation](engine-lifecycle-integration/validation.json).

## Previous checkpoint: ARM architecture inspection (ADR-133)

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

[Checkpoint](architecture-info-unit/CHECKPOINT.md) |
[Validation](architecture-info-integration/validation.json).

## Previous checkpoint: Concrete-state transplant (ADR-132)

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

[Checkpoint](concrete-state-unit/CHECKPOINT.md) |
[Validation](concrete-state-integration/validation.json).

## Previous checkpoint: Context symbolic assignment (ADR-131)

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

[Checkpoint](symbolic-assignment-unit/CHECKPOINT.md) |
[Validation](symbolic-assignment-integration/validation.json).

## Previous checkpoint: Context taint capability (ADR-130)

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

[Checkpoint](context-taint-unit/CHECKPOINT.md) |
[Validation](context-taint-integration/validation.json).

The following ADR-129 checkpoint is historical; ADR-112 remains the delivery policy.

## Active delivery policy (ADR-112, 2026-11-25)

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

[Current checkpoint](concolic-unit/CHECKPOINT.md) |
[Validation](concolic-integration/validation.json).

The user requested capability-sized migration units, affected tests during
development and full regression at integration milestones. Follow
[delivery-plan.md](delivery-plan.md) for unit boundaries, validation and
the proposed F1-F4 capability sequence. Related APIs and required callers
belong to one claim; internal steps do not each require another checkpoint.
This policy supersedes older per-API planning/stopping instructions below,
while preserving their behavior contracts and historical evidence.

| Current item | State | Next action |
| --- | --- | --- |
| Explicit concrete callbacks and lazy inputs | Done, ADR-136; `codex-explicit-callback-2026-11-26` | [Capability and validation](explicit-callback-unit/CHECKPOINT.md). |
| Sparse memory images and range invalidation | Done, ADR-135; `codex-memory-image-2026-11-26` | [Capability and validation](memory-image-unit/CHECKPOINT.md). |
| Context engine lifecycle and reusable analysis sessions | Done, ADR-134; `codex-engine-lifecycle-2026-11-26` | [Capability and validation](engine-lifecycle-unit/CHECKPOINT.md). |
| ARM architecture inspection and patch preparation | Done, ADR-133; `codex-architecture-info-2026-11-26` | [Capability and validation](architecture-info-unit/CHECKPOINT.md). |
| Concrete-state transplant and ARM consumers | Done, ADR-132; `codex-concrete-state-2026-11-26` | [Capability and validation](concrete-state-unit/CHECKPOINT.md). |
| Context manual symbolic state assignment | Done, ADR-131; `codex-symbolic-assignment-2026-11-26` | [Capability and validation](symbolic-assignment-unit/CHECKPOINT.md). |
| Context taint inspection and propagation | Done, ADR-130; `codex-context-taint-2026-11-26` | [Capability and validation](context-taint-unit/CHECKPOINT.md). |
| Context concolic replay and path inspection | Done, ADR-129; `codex-concolic-2026-11-26` | [Usable capability and validation](concolic-unit/CHECKPOINT.md). |
| ARM basic-block simplification | Done, ADR-128; `codex-block-simplification-2026-11-25` | [Usable capability and validation](block-simplification-unit/CHECKPOINT.md): DSE, CPU snapshots, donor callbacks, address dependencies, padding and public callers together. |
| Symbolic program export | Done, ADR-127; `codex-symbolic-export-2026-11-25` | [Usable Python/SMT exports and validation](symbolic-export-unit/CHECKPOINT.md); ARM callers and both formats form one capability. |
| Capability delivery and test cadence | Accepted, ADR-112 | Apply to subsequent migration work. |
| F1: AArch64 integer data-flow blocks | Done, ADR-113; codex-f1-2026-11-25 | [Usable capability and validation](aarch64-dataflow-unit/CHECKPOINT.md). |
| F2: AArch64 conditional paths | Done, ADR-114; codex-f2-2026-11-25 | [Usable programs and validation](aarch64-controlflow-unit/CHECKPOINT.md). |
| F3: ARM32/Thumb program execution | Done, ADR-115; `codex-f3-2026-11-25` | [Usable programs and validation](arm32-execution-unit/CHECKPOINT.md). |
| F4a: AArch64 bit manipulation programs | Done, ADR-116; `codex-f4a-2026-11-25` | [Usable workloads and validation](aarch64-bitops-unit/CHECKPOINT.md). |
| F4b: AArch64 arithmetic programs | Done, ADR-117; `codex-f4b-2026-11-25` | [Public workloads and validation](aarch64-arithmetic-unit/CHECKPOINT.md). |
| F4c: AArch64 conditional selection | Done, ADR-118; `codex-f4c-2026-11-25` | [Public workloads and validation](aarch64-select-unit/CHECKPOINT.md). |
| F4d: AArch64 conditional comparisons | Done, ADR-119; `codex-f4d-2026-11-25` | [Public workloads and validation](aarch64-comparison-unit/CHECKPOINT.md). |
| F4e: ARM32/Thumb integer programs | Done, ADR-120; `codex-f4e-2026-11-25` | [Public workloads and validation](arm32-integer-unit/CHECKPOINT.md). |
| F4f: ARM field parsing and packing programs | Done, ADR-121; `codex-f4f-2026-11-25` | [Public workloads and validation](arm-field-unit/CHECKPOINT.md). |
| F4g: AArch64 memory programs | Done, ADR-122; `codex-f4g-2026-11-25` | [Public workloads and validation](aarch64-memory-unit/CHECKPOINT.md). |
| F4h: AArch64 system and authenticated control programs | Done, ADR-123; `codex-f4h-2026-11-25` | [Acceptance, dependencies and impact](aarch64-system-plan.md). |
| F4i: AArch64 native SIMD programs | Done, ADR-124; `codex-f4i-2026-11-25` | [Acceptance, dependencies and impact](aarch64-simd-plan.md). |
| F4j: ARM32/Thumb packet memory and exclusive updates | Done, ADR-125; `codex-f4j-2026-11-25` | [Acceptance and impact](arm32-memory-plan.md). |
| F4k: ARM32 stack, table dispatch and DSP programs | Done, ADR-126; `codex-f4k-2026-11-25` | [Acceptance and impact](arm32-completion-plan.md). |
| Native ARM execution routing | Complete, ADR-126 | 175/175 AArch64 and 92/92 ARM32 IDs; retain finite-form and native source limits. |
| NOP/common IR | Complete, ADR-111 | Reuse its implementation and recordings in the execution capability. |

ADR-129 is the latest completed implementation checkpoint. The ADR-128 results below are historical.

Solver-free block simplification is available through owner and scoped
`simplify_block` APIs. One capability includes native CPU snapshots, exclusive
tags, fresh temporary engines/modes, donor concrete callbacks and LEA refresh,
transitive register/memory and address dependencies, native fault/error behavior,
sorted/rebased output and raw NOP padding. The public example reduces three
overwritten AArch64 writes to one. Existing production cores are reused.

All 1,748 new cases match; gate passes 12/12 and four shadow modes are clean.
All 73 retained native/Rust corpora freshly match 296,508 cases; final rebuilt
Rust replay matches 298,256 cases across 74 adapters, bound to final source and
DLL hashes. All 16 affected gates and workspace fmt/check, warnings-denied
Clippy, 1,223 tests and debug/release builds pass. Twelve public tests include
64 independent optimized-program integer checks. The complete fixture measures
3,717.994 us native versus 534.395 us Rust (6.96x), including setup, two
simplifications, observations, JSON and bridge; this is not application speed.

[Current checkpoint](block-simplification-unit/CHECKPOINT.md) |
[Validation](block-simplification-integration/validation.json).

The initial 1,723 expected cases remain an exact byte prefix; 25 native
transport cases extend coverage. Native Thumb/IT snapshot omission, donor
callbacks and fault behavior remain intact. ARM UDF now reaches its native
undefined-instruction fault through common IR. No tolerance, known difference,
source activation or historical gate waiver is introduced. Whole-library
migration, DOT equivalence and existing solver/LLVM, lifecycle and release-target
decisions remain open. No capability is currently claimed; continue with one
coherent capability after the next user continuation.

The following ADR-127 results are historical.

Complete symbolic program Python/SMT export is available through the existing
binding-free AST, ArmContext and CallbackContext APIs. One capability includes
sorted SSA/declarations, helpers, comments/disassembly, SMT assertions and
complete AArch64/ARM32/Thumb callers, plus a runnable public example.

All 2,774 new cases match; gate is 12/12 and four shadows have zero mismatches.
All 72 retained native/Rust corpora freshly match 293,734 cases; the final
rebuilt Rust replay matches 296,508 cases across 73 adapters, bound to final
source and DLL hashes. Eight affected gates, workspace fmt, locked offline
all-target check, warnings-denied Clippy, 1,209 tests and debug/release builds pass.
Executed Python passes 68 independent integer/ARM checks and the public example.
The full C++ fixture benchmark is 540.111 us native versus 50.267 us Rust
(10.74x), including setup, three exports, JSON and bridge; this is not application speed.

[Current checkpoint](symbolic-export-unit/CHECKPOINT.md) |
[Validation](symbolic-export-integration/validation.json).

The initial Python-binding SMT parser error remains recorded; a separate C++
observer supplies complete flag/null/NUL coverage. No expected output, tolerance,
known difference, source activation or historical gate waiver is introduced.
Whole-library migration remains incomplete. DOT equivalence and the existing
solver/LLVM, lifecycle and release-target decisions remain open. No capability
is currently claimed; inventory the next coherent capability after user continuation.

The following ADR-126 results are historical.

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

[Current checkpoint](arm32-completion-unit/CHECKPOINT.md).

AArch64 has Rust routes for all 175 native-dispatched instruction IDs and
ARM32/Thumb for all 92, subject to the finite recorded-form boundaries and
explicit native source/decoder limits. This completes native ARM instruction
handler routing, not the whole library. Solver/LLVM integration, lifecycle
aliases and release-target decisions retain their existing boundaries.
No capability is currently claimed; continue with one coherent capability
under ADR-112 after the next user continuation.

The following ADR-125 results are historical.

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

[Current checkpoint](arm32-memory-unit/CHECKPOINT.md).

AArch64 retains routes for all 175 native-dispatched IDs (ADR-124's finite
form limits still apply). ARM32 now routes 77 of 92 native-dispatched IDs.
F4j is complete; the 15 open ARM32 IDs are ADR, LDM/STM/STMIB/PUSH/POP,
TBB/TBH, PKHBT/PKHTB, SMLABB/SMLABT/SMLATB/SMLATT and UMAAL. Inventory a
coherent stack/multi-register or packed-integer capability next. Whole-library
migration remains incomplete; no capability is currently claimed. Solver/LLVM,
lifecycle aliases and release-target decisions retain their existing boundaries.

The following ADR-124 results are historical.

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

[Current checkpoint](aarch64-simd-unit/CHECKPOINT.md).

F1-F3 and F4a-F4i are delivered. Static source inventory finds Rust routes for
all 175 instruction IDs in the pinned native AArch64 dispatch. This is handler
routing coverage, not all-encoding or arbitrary prepared-operand conformance.
The recorded forms and explicit native errors remain the supported boundary.
Native-unsupported SIMD families (including LD1/LD2, DUP, XTN2 and floating
arithmetic), PAC/AUT aliases, PSTATE and LDAXP/STLXP remain source/decoder limits.
Remaining ARM32/Thumb families can be inventoried for the next capability;
solver/LLVM, lifecycle aliases and new release targets retain existing decisions.
Whole-library migration is incomplete. No capability is currently claimed.

The following ADR-123 results are historical.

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

[Current checkpoint](aarch64-system-unit/CHECKPOINT.md).

F1-F3 and F4a-F4h are delivered. AArch64 remains the priority before further
ARM32/Thumb work. Remaining native AArch64 scope is SIMD, including LD3/LD4
structure loads, MOVI/FMOV/UMOV/XTN and vector forms of shared handlers.
Inventory decoder/oracle forms before claiming that capability. Native-unsupported
PAC/AUT aliases, PSTATE forms and LDAXP/STLXP remain explicit source/decoder
limits. Solver/LLVM, lifecycle aliases and new release targets retain their
existing decisions. Whole-library migration is incomplete.

The following ADR-122 results are historical.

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

[ADR-122 checkpoint](aarch64-memory-unit/CHECKPOINT.md).

F1-F3 and F4a-F4g are delivered. The current priority is completion of
AArch64 before further ARM32/Thumb porting, using capability-sized units.
Remaining AArch64 groups include ADR/ADRP, system/barrier/fault behavior,
authentication/control forms and SIMD (including LD3/LD4 structure loads and
vector forms of shared handlers). Source and oracle/decoder support must be
inventoried before claiming each group. LDAXP/STLXP have enum values but no
native dispatch. Solver/LLVM, active lifecycle aliases and new release targets
retain their existing scope decisions. Whole-library migration is incomplete.

The following ADR-121 results are historical.

ADR-121 was completed previously.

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

[Current checkpoint](arm-field-unit/CHECKPOINT.md).

F1-F3 and F4a-F4f are delivered. Remaining memory handlers, further scalar/DSP
families and SIMD remain open, along with solver/LLVM, active lifecycle aliases
and new release targets. Whole-library migration is incomplete. Continue with
one coherent workload capability under ADR-112 and rust-anything.

The following ADR-120 results are historical.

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

[Current checkpoint](arm32-integer-unit/CHECKPOINT.md).

F1-F3 and F4a-F4e are delivered. General bitfields, further ARM32 scalar/DSP
handlers, remaining memory handlers and SIMD remain open. Solver/LLVM,
active lifecycle/suspended aliases and new targets remain open.
Whole-library migration is incomplete. Continue with one coherent workload
capability under ADR-112 and rust-anything, keeping related handlers together.

The following ADR-119 results are historical.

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

[Previous checkpoint](aarch64-comparison-unit/CHECKPOINT.md).

F1-F3 and F4a-F4d are delivered. Remaining F4 families include ARM32
logical/other shifts and additional arithmetic, general bitfields, other memory
handlers and SIMD. Solver/LLVM, active lifecycle/suspended aliases and new
targets remain open. Whole-library migration is incomplete. Continue with one
coherent workload capability under ADR-112 and rust-anything.

The following ADR-118 results are historical.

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

[Previous checkpoint](aarch64-select-unit/CHECKPOINT.md).

F1-F3 and F4a-F4c are delivered. Remaining F4 families include ARM32
logical/other shifts and additional arithmetic, general bitfields, conditional
comparisons, other memory handlers and SIMD. Solver/LLVM, active lifecycle/
suspended aliases and new targets remain open. Whole-library migration is
incomplete. Continue with one coherent workload capability under ADR-112
and rust-anything.

The following ADR-117 results are historical.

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

[Current checkpoint](aarch64-arithmetic-unit/CHECKPOINT.md).

F1-F3, F4a and F4b are delivered. Remaining F4 families include ARM32
logical/other shifts and additional arithmetic, general bitfields, conditional
selects, other memory handlers and SIMD. Solver/LLVM, active lifecycle/suspended
aliases and new targets remain open. Whole-library migration is incomplete.
Continue with one coherent workload capability under ADR-112 and rust-anything.

The following ADR-116 results are historical.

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

F1-F3 and F4a are delivered; remaining F4 families stay open.
[Current checkpoint](aarch64-bitops-unit/CHECKPOINT.md).

The following ADR-115 results are historical.
ADR-115 completed F3.
All 13,663 new cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All 60 retained adapters freshly match
124,912 cases. Affected F1/F2/NOP/ARM32 gates pass 12/12;
the measured map has 61 adapters/138,575 cases with unchanged recording
source pins. Fourteen public capability tests, two shift tests and one
transport test join 1,008 passing workspace tests; fmt/check/Clippy and
debug/release builds pass. Isolated fixture averages are 386.761 us
native versus 260.136 us Rust, 1.49x including setup, observations,
JSON, traversal and bridge. This is not an application-speed claim.
Three execution capabilities, F1-F3, are complete; whole-library migration
remains open. See [validation](arm32-execution-integration/validation.json).
The following entries
retain the historical state and checkpoint instructions at their dates.

## Historical checkpoints

ADR-111 completes the approved ADR-110 NOP/common IR implementation
(2026-11-25), claim `codex-ir-nop-2026-11-25` (done).

[Checkpoint](ir-nop-unit/CHECKPOINT.md) |
[Validation](ir-nop-integration/validation.json) |
[Preservation](ir-nop-integration/AUDIT.md) |
[Measured map](ir-nop-integration/PORT_MAP.md).

Owner process_nop/build_nop_semantics execute real ARM32/Thumb/AArch64
NOP with symbolic PC creation/assignment, physical writes, taint and common
pre/post IR. Live decoding shares existing stages; LEAs initialize before
old effects clear. Sticky instruction taint, ONLY_ON_SYMBOLIZED priority,
per-node effect filtering and registry removal/concretization retain native
ordering. Prepared type 0 returns FAULT_UD=3 and still postprocesses.
Other types use the approved explicit migration-unit error before IR
mutations. Short handle borrows and the prior processing buffer guard
implement the approved Rust boundaries; no whole Instruction/Context clone
or new production dependency is introduced.

All 3,087 recorded cases match, including 2,876 frozen inputs. Gate passes
12/12, four shadow modes have zero mismatches, and 21 binding-free tests,
three bridge tests and 24 extra transport cases pass. The fresh native
matrix checks 2,780 complete compositions and 27,800 repeat comparisons,
retaining 86,974 ordered rows and 113,372 Python assertions/pass. Shared
native primitives limit independent modeling as documented in MODEL-REVIEW.

All 57 retained adapters freshly match 109,808 native/Rust cases. The map
now has 58 adapters/112,895 cases with unchanged recording pins. Workspace
fmt, locked offline all-target check, warnings-denied Clippy, 962 tests and
debug/release builds pass. Fixture timing is 255.013 us native versus
119.108 us Rust (2.14x), including JSON/observations/bridge; no application
speed claim follows.

The 7,351-file entry boundary retains 7,343 unchanged in-place files and
eight exact before-images. Recordings/bindings were sealed before production
edits; original C++, frozen planning and historical verifiers retain bytes.
No tolerance, known difference, waiver or source activation occurs.

| Current bounded unit | State | Next action |
| --- | --- | --- |
| NOP execution and common IR lifecycle | Done, ADR-111 | Stop; later units require separate plans |

General ISA dispatch, HINT, scoped/block/nested execution, active lifecycle,
suspended aliases, full graph/destructor lifetimes, allocator exhaustion,
solver and LLVM remain separate. Whole-library migration is incomplete.

The following ADR-110 and older notes are historical; the approval and
implementation proposed in ADR-110 are complete under ADR-111.

ADR-110 completes native NOP/common IR planning (2026-11-25), claim
`codex-ir-nop-plan-2026-11-25` (planning done).
[Concrete plan](ir-nop-plan.md) |
[Primary-source research](research/ir-nop-contracts.md) |
[Validation](ir-nop-planning/validation.json) |
[Preservation](ir-nop-planning/AUDIT.md).

Propose owner process_nop/build_nop_semantics over live InstructionHandles,
reusing real decode, symbolic PC creation/assignment, taint and common IR.
LEA initializes before old effects clear; retain native guards, PC width/
odd-bit behavior, sticky taint, mode priority and callback failure ordering.
Explicit prepared type 0 returns native FAULT_UD and still postprocesses.
Known non-NOP types need the proposed explicit Rust migration-boundary error,
never false success or a fabricated native fault. Safe handle-borrow errors
and the existing processing buffer guard are explicit Rust boundaries.

All 2,780 finite native scenarios match complete source-derived IR/NOP
decompositions; ten further repeats yield 27,800 exact comparisons.
One pass retains 86,974 complete ordered rows and checks 113,372 explicit
Python invariants. Five equivalent transports and 91 invalid requests
freeze 2,876 future bridge inputs. Both native paths share decoder/LEA/
symbolic/CPU/AST primitives and serializers. Callback-error partial states
and graph/decoder payloads remain native regression evidence; Python's
independent checks have the exact bounds in MODEL-REVIEW.md.

All 7,325 pre-existing files are preserved by 7,322 unchanged in-place bytes
and three exact tracking-document before-images. Fresh retained map-pin
checks keep 57 adapters/109,808 cases and unchanged recording sources.
Production/Cargo, previous cases/bindings, original C++ and historical
verifiers retain bytes. Earlier Rust gate/diff/workspace/benchmark results
remain ADR-109 historical evidence. No new Rust port is claimed here.

| Current bounded unit | State | Next action |
| --- | --- | --- |
| NOP execution and common IR lifecycle | Native planning done, ADR-110 | Approve this concrete unit and explicit Rust API boundaries before implementation |

HINT, general ISA dispatch, scoped/block/nested execution, suspended aliases,
active lifecycle/donor replacement, full graph/destructor lifetimes,
allocator exhaustion, solver and LLVM remain separate. Whole-library
migration is incomplete. Load rust-anything next.

The following ADR-109 and older notes are historical. ADR-109 remains
complete; its statement that no next-unit work had started was true at
that earlier checkpoint.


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

| Current bounded unit | State | Next action |
| --- | --- | --- |
| Mutable-filter memory disassembly | Done, ADR-109 | Stop; later units require separate plans |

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

| Current bounded unit | State | Next action |
| --- | --- | --- |
| Mutable-filter memory disassembly | Native planning done, ADR-108 | Approve the concrete unit and explicit boundaries before implementation |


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

| Current bounded unit | State | Next action |
| --- | --- | --- |
| Memory disassembly stopping after control flow | Done, ADR-107 | Stop; the mutable-filter overload requires its own plan |

Stop at this completed approved unit; no next-unit work has started.
The mutable memory-filter overload needs a separate native plan. Suspended
result/current-instruction alias mutation, active lifecycle/donor routing,
custom callback opcode/LEA/size edits, full graph/destructor lifetimes,
arbitrary opcodes, ARM execution/IR, solver and LLVM remain separate.
Load rust-anything next; whole-library migration remains incomplete.

The following ADR-106 and older notes are historical; ADR-106 approval
and implementation are complete under ADR-107.

ADR-106 completes native memory disassembly stopping after control-flow
planning (2026-11-25), claim
`codex-control-flow-disassembly-plan-2026-11-25` (planning done).
[Concrete plan](control-flow-disassembly-plan.md) |
[Primary-source contracts](research/control-flow-disassembly-contracts.md) |
[Validation](control-flow-disassembly-planning/validation.json) |
[Preservation](control-flow-disassembly-planning/AUDIT.md).

Propose owning/scoped disassemble_until_control_flow(u64) -> BasicBlock.
Guard architecture before undefined starts; fetch all sixteen bytes, decode
with the actual CPU, append a copy without rebasing labels, advance the
wrapping original cursor and include/stop at the first control-flow flag.
Do not use BasicBlock::add or derive memory cursors from PC-fallback labels.
Errors return no partial block but retain Context/callback/memory/IT state.
Pending IT also survives a successful stop. Native copied Thumb is never
read; the proposed Rust return follows existing clone(false). Proposed
fallible one-slot growth after decode is an explicit Rust capacity boundary,
with no count cap or native allocator-message equivalence.

All 4,306 native scenarios match complete single-decoder compositions and
ten further repeats (43,060 comparisons), retaining 215,104 ordered rows and
436,777 Python source-derived assertions/pass. Six valid JSON variants and
67 invalid requests freeze 4,379 future inputs. Full decoded fields, late
errors and hidden IT probes remain native regression data; no independent
decoder is claimed. Analyzer selects one ready wave-0 PyO3 adapter.

The 7,037-file entry boundary retains 7,034 unchanged files and three exact
document before-images. A fresh retained recording-pin map check keeps 55
adapters/101,500 cases using ADR-105 mirrors. Prior Rust checks/benchmarks
remain historical. No production/Cargo edits, new bridge, Rust recordings,
diff/gate/benchmark/shadow or activation occurs in this planning checkpoint.

| Current bounded unit | State | Next action |
| --- | --- | --- |
| Memory disassembly stopping after control flow | Planning done, ADR-106 | Await approval of the concrete implementation and copy/capacity boundaries |

Reproduce with control-flow-disassembly-planning/build.py and verify.py using
isolated Python 3.14.6; keep builds and DLL-loaded verification separate.
Mutable filters, custom callback opcode/LEA/size edits, active lifecycle/donor
routing, full graph/destructor lifetimes, ARM execution/IR, solver and LLVM
remain separate. Whole-library migration remains incomplete.

The following ADR-105 and older notes are historical.

ADR-105 completes the approved ADR-104 Context in-place BasicBlock
disassembly unit (2026-11-25), claim `codex-block-disassembly-2026-11-25`
(done). [Checkpoint](block-disassembly-unit/CHECKPOINT.md) |
[Validation](block-disassembly-integration/validation.json) |
[Preservation](block-disassembly-integration/AUDIT.md) |
[Measured map](block-disassembly-integration/PORT_MAP.md).

Owning/scoped disassemble_block methods iterate actual live instructions,
assign the caller cursor before each decode and wrapping-add decoded size
to that original cursor. PC fallback changes only an instruction label.
Preserve partial errors, untouched suffixes, initialized Thumb, opcode tails,
graph/effect identities, callback suppression/reentry and CPU IT/live mode.
The existing size guard runs per visited element after cursor assignment.
Production dependencies remain unchanged and binding-free; no unsafe is added.

All 1,688 cases match, including all 1,477 frozen inputs. Gate 12/12, four
clean shadow modes, 16 binding-free tests, two bridge tests and 24 extra
transport traps pass. The unchanged native matrix retains 13,830 repeat
comparisons, 36,213 complete rows and 101,766 source-derived checks/pass.
Both native compositions share a decoder; decoded fields, late failures and
hidden IT effects remain complete regression observations.

All 54 retained adapters freshly match 99,812 native/Rust cases. The measured
map has 55 adapters/101,500 cases and unchanged recording pins. Workspace
fmt/check/Clippy, 894 tests and debug/release builds pass. Isolated scenario
timing is 686.954 us native versus 582.097 us Rust (1.18x), including setup,
JSON, observations and bridge; no direct API/application-speed claim.

The 6,922-file entry dirty boundary is retained through 6,915 unchanged
files and seven exact before-images. Cargo adds only the verification
package. Frozen planning, prior recordings/bindings, original C++, source/
dependency pins and historical verifier boundaries retain bytes.

| Current bounded unit | State | Next action |
| --- | --- | --- |
| Context in-place BasicBlock disassembly | Done, ADR-105 | Stop; next proposed work is a separate memory control-flow-stop plan |

Reproduce with block-disassembly-unit/verify.py using isolated Python 3.14.6.
No source activation or next-unit implementation occurs. Same suspended
block/element alias mutation, active lifecycle/donor routing, custom callback
opcode/LEA/size edits, memory filter/control-flow-stop overloads, full graph/
destructor lifetimes, ARM execution/IR, solver and LLVM remain separate.
Whole-library migration is incomplete.

The following ADR-104 planning notes are historical; its concrete plan and
explicit boundaries were approved and implemented under ADR-105.

ADR-104 completes native Context in-place BasicBlock disassembly planning
(2026-11-25), claim `codex-block-disassembly-plan-2026-11-25`
(planning done). [Concrete plan](block-disassembly-plan.md) |
[Primary-source contracts](research/block-disassembly-contracts.md) |
[Validation](block-disassembly-planning/validation.json) |
[Preservation](block-disassembly-planning/AUDIT.md).

Propose owning/scoped disassemble_block(&mut BasicBlock, u64), reusing live
stored instructions and the actual single-instruction decoder/CPU. Assign
each caller cursor before decoding and advance from that cursor by decoded
size with u64 wrapping. PC fallback changes only the instruction label.
Preserve partial errors, untouched suffixes, initialized slot Thumb,
effects/graph identities, IT and callback suppression/reentry. Apply the
existing safe size guard per visited element after its cursor assignment.
No new external production dependency or unsafe is proposed.

All 1,383 native scenarios match complete single-decoder compositions and
ten further repeats (13,830 comparisons). One pass retains 36,213 complete
ordered rows and checks 101,766 explicit source-derived invariants. Six
equivalent variants and 88 invalid requests freeze 1,477 future inputs.
Complete decoded fields, late failures and hidden IT remain native regression
evidence; both decomposition paths use the same decoder. Analyzer selects
one ready wave-0 adapter without keep/blocked/external-dependency entries.

The 6,897-file initial dirty boundary is preserved through 6,894 identical
files and three document before-images. A fresh recording-pin map check
retains 54 adapters/99,812 cases through ADR-103 mirrors. Previous Rust
diff/gate/workspace/benchmark results remain historical. No production/Cargo,
bridge, rust-anything recording, new Rust gate, shadow or activation occurs.

| Current bounded unit | State | Next action |
| --- | --- | --- |
| Context in-place BasicBlock disassembly | Native planning done, ADR-104 | Await approval of the concrete implementation unit and explicit boundaries |

Use block-disassembly-planning/build.py then verify.py with isolated Python
3.14.6; phases are native, map and report. Keep compilation and DLL-loaded
verification separate. Same-suspended-block mutation, active lifecycle/donor
routing, custom callback opcode/LEA/size edits, memory filter/control-flow-stop
overloads, full graph/destructor lifetimes, ARM execution/IR, solver and LLVM
remain separate. Whole-library migration is incomplete.

The following ADR-103 and older checkpoint notes are historical; they do
not authorize implementation of the new ADR-104 proposal.

ADR-103 completes the approved ADR-102 standalone BasicBlock value container
(2026-11-24), claim `codex-basic-block-2026-11-24` (done).
[Checkpoint](basic-block-unit/CHECKPOINT.md) |
[Validation](basic-block-integration/validation.json) |
[Preservation](basic-block-integration/AUDIT.md) |
[Measured map](basic-block-integration/PORT_MAP.md).

The shared binding-free BasicBlock reuses verified Instruction. Vector
construction preserves supplied addresses; append rebases only a new
non-first instruction; remove never rebases survivors. Full-u32 size
metadata, wrapping u64 addresses, exact endpoint errors, newline-joined
printing, independent value payloads and shared graph handles are preserved.
Assignment and erase retain initialized destination-slot Thumb. New copies
use ADR-029 false; native uninitialized copied Thumb is never queried.
External raw Vec operations follow the approved Rust move/allocation boundary.
No production dependency or unsafe is added.

Exact diff passes 1,431/1,431, including every one of 1,220 frozen inputs;
gate passes 12/12. Four shadow modes have zero mismatches. Twelve binding-free
tests, two bridge tests and 24 extra transport traps pass. The native matrix
retains 11,460 repeat comparisons, 17,766 complete defined rows and 59,022
source-derived checks/pass. Seed operand/effect metadata remains native
regression input rather than an independently implemented graph model.
All 53 retained adapters freshly match 98,381 cases; the measured map has
54 adapters/99,812 cases. Workspace fmt/check/Clippy, 876 tests and debug/
release builds pass. Final isolated scenario timing is 848.112/724.562 us
native/Rust (1.17x), including setup, JSON, observations and bridge; no
direct API or application-speed claim.

The 6,785-file initial dirty boundary is retained through 6,778 unchanged
files and seven exact before-images, including a separately documented
skill-required glossary mapping. Root Cargo adds only the verification
package. Frozen planning, prior recordings/bindings, original C++, source/
dependency pins and historical evidence retain their boundaries.

| Current bounded unit | State | Next action |
| --- | --- | --- |
| Standalone BasicBlock value container | Done, ADR-103 | Stop; await direction for a separate Context block-disassembly plan |

Reproduce with basic-block-unit/verify.py using isolated Python 3.14.6.
No original-source activation or next-unit work is included. Context block/
filter/control-flow-stop decoding, full graph/destructor lifetimes, active
lifecycle/donor routing, custom callback LEA/size edits, ARM execution/IR,
solver and LLVM remain separate. Whole-library migration is incomplete.

The following ADR-102 planning notes are historical; the plan and its safe
boundaries were approved and implemented under ADR-103.

ADR-102 completes native planning for the standalone BasicBlock value
container (2026-11-24), claim `codex-basic-block-plan-2026-11-24`
(planning done). [Concrete plan](basic-block-plan.md) |
[Primary-source contracts](research/basic-block-contracts.md) |
[Validation](basic-block-planning/validation.json) |
[Preservation](basic-block-planning/AUDIT.md).

Propose one shared std-only BasicBlock over verified Instruction, preserving
vector constructor versus add address rules, wrapping arithmetic, erase
without rebasing, exact endpoint errors, printing and shared graph identity.
Explicit assignment/removal must preserve initialized destination Thumb;
new Rust copies follow ADR-029 copied-false. Native uninitialized copied
Thumb is never queried. Raw mutable Vec operations have a separate documented
Rust move-semantics boundary; approval must include these safe policies.

The 1,146 native scenarios repeat ten times (11,460 exact comparisons),
retaining 17,766 complete defined rows and checking 59,022 source-derived
invariants/pass. Six equivalent JSON variants and 68 invalid requests freeze
1,220 future inputs. Complete seed operand/effect payloads remain native
regression inputs rather than an independently reimplemented graph model.
Analyzer selects basic_block.py, one ready wave-0 adapter, with no keep,
blocked or external-dependency entries. Production needs no new crate.

The 6,758-file initial dirty boundary is preserved through 6,755 unchanged
files and three exact tracking-document before-images. A fresh recording-
pin map check retains 53 adapters/98,381 cases using ADR-101's mirrors;
last diffs and workspace tests remain historical. No new Rust bridge,
diff, gate, benchmark, shadow or activation is claimed. Existing production,
Cargo, prior recordings/bindings and historical evidence retain their bytes.

| Current bounded unit | State | Next action |
| --- | --- | --- |
| Standalone BasicBlock value container | Native planning done, ADR-102 | Await concrete implementation approval, including safe Thumb/Vec boundaries |

Use basic-block-planning/build.py and verify.py with isolated Python 3.14.6
as in the plan. Native, map and report phases preserve frozen evidence.
BasicBlock is a prerequisite for separately planned Context block and
filter/control-flow-stop overloads; none is implemented by this checkpoint.
ARM execution/IR, custom callback LEA/size edits, active lifecycle/donor
routing, full graph/destructor lifetimes, solver and LLVM remain separate.
Whole-library migration remains incomplete; load rust-anything next.

The following notes describe completed ADR-101 and older checkpoints.

ADR-101 completes the user-approved ADR-100 Context count-bounded memory
disassembly implementation (2026-11-24), claim
`codex-memory-disassembly-2026-11-24` (done).
[Checkpoint](memory-disassembly-unit/CHECKPOINT.md) |
[Validation](memory-disassembly-integration/validation.json) |
[Preservation](memory-disassembly-integration/AUDIT.md) |
[Measured map](memory-disassembly-integration/PORT_MAP.md).

ArmContext and CallbackContext expose disassemble_memory(address, count),
using the actual CPU and existing captured-address byte helper. Fetches,
PC/cursor separation, nested callbacks, sticky failures and retained IT state
match the defined native corpus. A minimal scoped clear_memory delegate
supports callback-clear fixtures; one source-derived ARM32 AL inversion arm
fixes nineteen frozen mismatches without changing any recording.

New diff: 3,773/3,773, including all 3,562 frozen inputs. Gate: 12/12.
Four shadow modes have zero mismatches; 24 additional transport traps pass.
All 52 retained adapters freshly match 94,608 cases. The measured map has
53 adapters/98,381 cases. Workspace fmt, locked offline all-target check,
warnings-denied Clippy, 862 tests and debug/release builds pass. Scenario
benchmark: 201.785 us native versus 111.605 us Rust, 1.81x including setup,
JSON, observations and bridge; no direct API or application speed claim.

Approved safe boundaries remain explicit: native copied Instruction Thumb
is uninitialized and never queried; Rust uses ADR-029 clone(false).
Capacity failure after the architecture guard uses the documented Rust
diagnostic, without native allocator-message parity or exhaustion probes.
The 6,648-file initial dirty boundary is preserved through 6,641 unchanged
files and seven exact before-images. Cargo adds only the verification
package; prior planning, recordings, bindings and source pins retain bytes.

| Current bounded unit | State | Next action |
| --- | --- | --- |
| Context count-bounded memory disassembly | Implementation done, ADR-101 | Stop; await user direction for a separate unit |

Reproduce with memory-disassembly-unit/verify.py as in the checkpoint.
No original-source activation or next-unit work is included. BasicBlock/
filter/control-flow-stop decoding, custom callback LEA/size edits, arbitrary
opcodes/metadata, active lifecycle/donor routing, full graph/destructor
lifetimes, ARM execution/IR, solver and LLVM remain separate. Existing
Capstone remains a partial fit (Rust 5.0.6 versus native 5.0.7).
Whole-library migration remains incomplete; load rust-anything next.

The following ADR-100 planning notes are historical; implementation and its
safe boundaries were subsequently approved and completed under ADR-101.

ADR-100 completes native Context count-bounded memory disassembly planning
(2026-11-24), claim `codex-memory-disassembly-plan-2026-11-24` (planning done).
[Concrete plan](memory-disassembly-plan.md) |
[Primary-source contracts](research/memory-disassembly-contracts.md) |
[Validation](memory-disassembly-planning/validation.json) |
[Measured retained map](memory-disassembly-planning/PORT_MAP.md).

Propose owner/scoped disassemble_memory(address, count), reusing the actual
CPU, ADR-099 in-place decoding and captured-address byte callback helper.
Preserve architecture/count/defined-byte ordering, 16 wrapping byte fetches,
mid-fetch mutations, cursor versus PC fallback, high ARM32 addresses,
per-kind sticky suppression, nested callback entry and retained Thumb IT.
BasicBlock and execution are not dependencies of this one count overload.

Native Instruction copy leaves returned Thumb uninitialized. The observer
never reads it. Proposed Rust follows existing ADR-029 clone(false); all
other defined fields remain exact. Capacity uses try_reserve_exact after
the architecture check with a documented Rust boundary error, without a
native allocator-message parity claim or giant-allocation probes. These
boundaries are explicit parts of the concrete implementation approval.

The 3,468 native scenarios repeat ten times (34,680 exact comparisons),
retaining 84,841 ordered rows and checking 684,115 explicit source-derived
invariants/pass. Every scenario calls twice to observe retry. Successful
decoded sizes feed some cursor checks; complete IDs/text/operands, late
decoder errors and hidden IT state remain native regression evidence.
Six transport variants and 88 invalid inputs freeze 3,562 future bridge cases.

All 52 retained adapters freshly match 94,608 native/Rust cases, and the
measured map preserves recording source pins. Workspace fmt, locked offline
all-target check, warnings-denied Clippy, 843 tests and debug/release builds
pass. The initially clean 6,563 tracked files retain their boundary through
6,560 unchanged files and three exact tracking-document before-images.
Production Rust/Cargo, recordings/generated bindings, source pins and
historical evidence retain their bytes; old verifiers are not resealed.

| Current bounded unit | State | Next action |
| --- | --- | --- |
| Context count-bounded memory disassembly | Native planning done, ADR-100 | Await concrete implementation approval, including safe boundaries |

Use memory-disassembly-planning/build.py and verify.py with isolated Python
3.14.6 as in the plan. Phases: native, workspace, retained, map, report.
Keep compilation and DLL-loaded phases separate. No new Rust bridge, diff,
gate, benchmark, shadow or activation is claimed. BasicBlock/filter decoding,
custom callback LEA/size mutations, arbitrary metadata/opcodes, active
lifecycle/donor routing, full graph/destructor lifetimes, ARM execution/IR,
solver and LLVM remain separate. Load rust-anything on continuation; the
whole-library migration is incomplete.

The following notes describe completed ADR-099 and earlier checkpoints.

ADR-099 implements the user-approved ADR-098 Context single-instruction
disassembly unit (done, 2026-11-24), claim
`codex-context-disassembly-2026-11-24`.
[Checkpoint](context-disassembly-unit/CHECKPOINT.md) |
[Validation](context-disassembly-integration/validation.json) |
[Preservation](context-disassembly-integration/AUDIT.md) |
[Measured map](context-disassembly-integration/PORT_MAP.md).

Owning/scoped disassemble methods now apply std-only typed incremental
updates from the existing CPU converters to the current shared Instruction.
Native early guards, PC callbacks/sticky retry, selected versus live Thumb,
IT state, partial headers/operands, opcode tail, AArch64 stored Thumb,
retained effects/roots and sticky flags keep their ordering. Opcode size
above 16 returns a safe Rust error before slicing or operand mutation.
No new external production dependency, unsafe code or execution/IR is added.

All 2,805 recorded cases match, including 2,594 frozen inputs. Gate passes
12/12; four shadow modes have zero mismatches. Twelve binding-free tests,
four adapter tests and 24 additional transport traps pass. The unchanged
2,500-scenario native matrix repeats ten times, retaining 27,426 complete
rows and checking 306,134 source-derived invariants/pass. Complete decoded
metadata, late errors and IT progression remain unprojected native regression
evidence outside the invariant model. Two additional complete error snapshots
match Rust and repeat ten times separately from the generated-case corpus.

All 51 retained adapters freshly match 91,803 native/Rust cases. The measured
map has 52 adapters/94,608 cases with unchanged recording source pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
843 tests and debug/release builds pass. Benchmark measurements include
scenario setup, JSON, observations and bridge costs; they establish no
direct-method or application speed claim.
Scenario timing is 329.147 us native versus 267.777 us Rust (1.23x), with a
ship verdict.

The initial 6,433-file dirty boundary is retained through 6,423 unchanged
files and ten exact before-images. Cargo adds only the verification package;
production dependency entries and historical evidence retain their bytes.
Historical verifiers are not resealed. No original-source activation occurs.

| Current bounded unit | State | Next action |
| --- | --- | --- |
| Context single-instruction disassembly | Done, ADR-099 | Stop at this completed approved unit |

Use context-disassembly-unit/verify.py with isolated Python 3.14.6 as in the
checkpoint. Keep compilation and DLL-loaded verification separate. Memory/
block decoding, same-instruction callback alias mutation, active lifecycle/
donor replacement, ARM execution/IR, solver and LLVM remain separate. No next
unit has started; load rust-anything on continuation. Whole-library migration
remains incomplete.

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

| Current bounded unit | State | Next action |
| --- | --- | --- |
| Context single-instruction disassembly | Native planning done, ADR-098 | Await concrete implementation approval |

The following notes describe completed ADR-097 and earlier checkpoints.

ADR-097 implements the user-approved ADR-096 LEA base/index CPU-validity
unit (done, 2026-11-24), claim `codex-lea-register-validity-2026-11-24`.
[Checkpoint](lea-register-validity-unit/CHECKPOINT.md) |
[Validation](lea-register-validity-integration/validation.json) |
[Preservation](lea-register-validity-integration/AUDIT.md) |
[Measured map](lea-register-validity-integration/PORT_MAP.md).

LeaRegisterValidity replaces the reader helper's segment-only flag. Both
callers compute CPU membership without concrete reads. Base/index validity
now controls working width and reads; foreign/INVALID fields use real zero
nodes. PC width priority, invalid-index subtraction structure, default
one-bit displacement, segments, callbacks, force/publication and sticky
retry retain their contracts. Ordinary entry-point signatures remain;
direct reader-helper users must pass the named validity value.

All 3,064 recorded cases match, including 2,853 frozen inputs. Gate passes
12/12; four shadow modes have zero mismatches. Nine binding-free tests,
three bridge tests and twenty-four additional JSON traps pass. The unchanged
2,724-scenario native matrix repeats ten times, retaining 25,054 rows and
checking 212,482 source-derived fields/pass. Complete SMT/hash/depth remain
native regression evidence outside the independent numeric model.

All 50 retained adapters freshly match 88,739 native/Rust cases. The measured
map has 51 adapters/91,803 cases with unchanged recording source pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
827 tests and debug/release builds pass. Scenario timing is 346.775 us native versus 38.467 us Rust (9.01x),
including setup/JSON/observations/bridge costs; no direct-method, ARM
execution or application speed claim.

The initial 6,242 files retain their boundary through 6,235 unchanged files
and seven exact before-images. Cargo adds only the verification package;
production dependencies, frozen planning and all prior evidence retain
their bytes. Historical verifiers are not resealed. No source activation.

| Current bounded unit | State | Next action |
| --- | --- | --- |
| LEA base/index CPU validity | Done, ADR-097 | Stop at the completed approved unit |

Use lea-register-validity-unit/verify.py with isolated Python 3.14.6 as in
CHECKPOINT.md. Keep builds and DLL-loaded phases separate. No next unit has
started. Arbitrary metadata/decorations/modes, zero-width displacement/GPR
fallback, active lifecycle/donor routing, BasicBlock, ARM execution/IR,
solver and LLVM remain separate. Load rust-anything next; migration is open.

The following notes describe the completed ADR-096 planning checkpoint.


ADR-096 completes native LEA base/index CPU-validity planning (2026-11-24),
claim `codex-lea-register-validity-plan-2026-11-24` (planning done).
[Concrete plan](lea-register-validity-plan.md) |
[Primary-source contracts](research/lea-register-validity-contracts.md) |
[Validation](lea-register-validity-planning/validation.json) |
[Measured retained map](lea-register-validity-planning/PORT_MAP.md).

Propose a documented LeaRegisterValidity value for the existing reader
helper and metadata-only validity at its two callers. CPU-valid base/index
must govern working width and read decisions. Preserve PC width priority,
invalid-index subtraction structure, actual zero nodes, default one-bit
displacement, segments, publication/force and sticky callback failure/retry.
No new dependency, lifecycle policy or source activation is proposed.

The 2,724 native scenarios repeat ten times, retaining 25,054 ordered rows
and checking 212,482 source-derived fields/pass. SMT/hash/depth remain
complete native regression fields outside the independent numeric model.
Six valid JSON variants and 123 invalid inputs freeze 2,853 future bridge
cases. The finite variable anchor and guarded foreign snapshots are explicit
in the plan. Zero-width-displacement/GPR fallback is not newly measured.

All 50 retained adapters freshly match 88,739 native/Rust cases; the measured
map preserves source pins. Workspace fmt, locked offline all-target check,
warnings-denied Clippy, 815 tests and debug/release builds pass. The initial
6,159 files retain their boundary through 6,156 unchanged files and three
exact documentation before-images. Production Rust, Cargo, recordings,
generated files and all historical evidence retain their bytes. No new Rust
bridge/diff/gate/benchmark/shadow or activation is claimed.

| Current bounded unit | State | Next action |
| --- | --- | --- |
| LEA base/index CPU validity | Native planning done, ADR-096 | Await approval of the concrete implementation plan |

Use lea-register-validity-planning/build.py, then verify.py with isolated
Python 3.14.6 as in the plan. Keep builds separate from DLL-loaded phases;
do not reseal historical verifiers. Broader metadata/decorations/modes,
lifecycle/donor routing, BasicBlock, ARM execution/IR, solver and LLVM remain
separate. Load rust-anything next. Whole-library migration remains open.

The following notes describe the completed ADR-095 implementation checkpoint.


ADR-095 implements the user-approved ADR-094 LEA segment unit (done,
2026-11-24), claim `codex-lea-segment-2026-11-24`.
[Checkpoint](lea-segment-unit/CHECKPOINT.md) |
[Validation](lea-segment-integration/validation.json) |
[Preservation](lea-segment-integration/AUDIT.md) |
[Measured map](lea-segment-integration/PORT_MAP.md).

The existing shared LEA builder adds a CPU-valid segment through its current
decorated reader and SX factory. Its two callers supply CPU validity without
concrete reads. Preserve unsigned extension wrap, AST structure, staged
callbacks, force/publication, retained symbolic roots and sticky failures.
No production dependency, unsafe code, lifecycle or source activation.

All 2,573 recorded cases exactly match, including 2,362 frozen inputs. Gate
passes 12/12; four shadow modes have zero mismatches. Ten binding-free tests,
three bridge tests and twenty-four additional JSON traps pass. The unchanged
native matrix repeats 2,232 scenarios ten times, with 23,340 ordered rows and
183,328 independently checked fields/pass. SMT/hash/depth remain unprojected
native regression fields beyond the independent numeric model.

All 49 retained adapters freshly match 86,166 native/Rust cases. The measured
map contains 50 adapters/88,739 cases with unchanged recording source pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
815 tests and debug/release builds pass. Scenario timing is 231.749 us native
versus 39.671 us Rust (5.84x), including JSON/setup/observations/bridge costs;
no direct LEA, ARM execution or application speed claim.

The initial 6,049 files retain their boundary through 6,042 unchanged files
and seven exact before-images. Cargo adds only the verification package;
existing dependency entries and production manifests are unchanged. Frozen
planning, all prior evidence and historical verifiers retain their bytes.

| Current bounded unit | State | Next action |
| --- | --- | --- |
| LEA valid-segment arithmetic | Done, ADR-095 | Stop at the completed approved unit |

Use lea-segment-unit/verify.py with isolated Python 3.14.6 as in CHECKPOINT.md.
Keep builds and DLL-loaded phases separate. No next unit has started.
Broader metadata/decorations/modes, lifecycle/donor routing, BasicBlock,
ARM execution/IR, solver and LLVM remain separate. Load rust-anything next.

The following notes describe the completed ADR-094 planning checkpoint.

ADR-094 completes native LEA segment planning (2026-11-24), claim
`codex-lea-segment-plan-2026-11-24` (planning done).
[Concrete plan](lea-segment-plan.md) |
[Primary-source contracts](research/lea-segment-contracts.md) |
[Validation](lea-segment-planning/validation.json) |
[Measured map](lea-segment-planning/PORT_MAP.md).

Propose the optional valid-segment stage in the existing shared LEA builder
and explicit current-CPU segment validity at its callers. Preserve unsigned
SX extension wrap, node structure, staged reads, failure publication and
sticky retry. No new dependency, lifecycle policy or source activation.
The 2,232 native scenarios repeat ten times; the model checks 183,328 fields
over 23,340 ordered rows/pass. SMT text/hash/depth remain complete native
regression observations outside the independent numeric model. The frozen
2,362 bridge inputs retain every output field without projection.

All 49 retained adapters freshly match 86,166 native/Rust cases. Workspace
fmt, locked offline all-target check, warnings-denied Clippy, 802 tests and
release build pass. The initial 5,967 files retain their boundary through
5,964 unchanged files and three exact documentation before-images. Production
Rust, Cargo and all historical evidence retain their bytes. No new Rust
bridge/diff/gate/benchmark/shadow or activation is claimed.

| Current bounded unit | State | Next action |
| --- | --- | --- |
| LEA valid-segment arithmetic | Native planning done, ADR-094 | Await approval of the concrete implementation plan |

Use lea-segment-planning/build.py, then verify.py with isolated Python 3.14.6
as in the plan. Keep builds and DLL-loaded phases separate; do not reseal
historical verifiers. Active lifecycle replacement, donor CPU routing,
BasicBlock simplification, broader operand validity, ARM execution/IR, solver
and LLVM remain separate. Load rust-anything on continuation.

The following notes describe the completed ADR-093 checkpoint.

ADR-093 implements the user-approved ADR-092 scoped Thumb unit (done,
2026-11-24), claim `codex-callback-thumb-2026-11-24`.
[Checkpoint](callback-thumb-unit/CHECKPOINT.md) |
[Validation](callback-thumb-integration/validation.json) |
[Preservation](callback-thumb-integration/AUDIT.md) |
[Measured map](callback-thumb-integration/PORT_MAP.md).

CallbackContext::is_thumb and set_thumb delegate to the existing owner with
concise owning/scoped docs. ARM32 queries/sets its actual flag; AArch64 and
unconfigured state are false/no-op. Pending PC/LEA work, CPU/engine owners,
callback storage/traversal/suppression and production dependencies retain
their existing algorithms. Every new callback Thumb observation is a real
scoped query, without cache or output projection. Historical ADR-091 traces
retain their recorded boundary and bytes.

All 1,412 new cases exactly match, including all 1,201 frozen planning inputs.
Gate passes 12/12; four shadow modes have zero mismatches. Eight binding-free
and three bridge Rust tests pass. The unchanged native matrix repeats 1,056
scenarios ten times, checking 25,400 complete ordered rows and 212,984 fields
per pass. Twenty-four additional native/Rust JSON traps match.

All 48 retained adapters freshly match 84,754 native/Rust cases; the measured
map has 49 adapters/86,166 cases with unchanged source pins. Workspace fmt,
locked offline all-target checks, warnings-denied Clippy, 802 tests and
debug/release builds pass. Scenario timing: 199.787 us native versus 56.832 us Rust (3.52x).
This includes fixture/JSON/observation/bridge costs, with a ship verdict; it
measures no direct-method, decoder, ARM execution or application speed.

The 5,862 initial files are preserved through 5,856 unchanged files and six
exact before-images. Cargo adds only the verification package; old dependency
entries, production manifests, frozen plans/recordings/generated files and
historical evidence retain their bytes. Older verifiers are not resealed.

| Current bounded unit | State | Evidence | Next action |
| --- | --- | --- | --- |
| Callback-scoped Thumb query/setter | Done; ADR-093 claim completed | 1,412 exact cases, gate 12/12, 84,754 retained cases and 802 workspace tests | Stop at this completed approved unit |

Reproduce via callback-thumb-unit/verify.py with isolated Python 3.14.6 as in
CHECKPOINT.md. Phases: workspace, retained, unit, bench, report. Keep builds
separate from DLL-loaded checks. No source activation or next-unit work.
Active lifecycle replacement, donor CPU routing, decoder/IT expansion,
BasicBlock simplification, segment arithmetic, ARM execution/IR, solver and
LLVM remain separate. Load rust-anything on continuation.

The following notes describe frozen ADR-092 planning and earlier checkpoints.

ADR-092 native Thumb-state planning is complete (2026-11-24), claim
`codex-callback-thumb-plan-2026-11-24`.
[Concrete plan](callback-thumb-plan.md) |
[Primary-source contracts](research/callback-thumb-contracts.md) |
[Validation](callback-thumb-planning/validation.json) |
[Measured map](callback-thumb-planning/PORT_MAP.md).

Propose only CallbackContext::is_thumb and set_thumb delegates with concise
owning/scoped documentation. Actual callback-local queries replace no older
trace: ADR-091 and all previous evidence retain their original boundaries.
ARM32 reads/writes its current flag; AArch64/unconfigured are false/no-op.
Pending odd/even PC writes, callback errors/sticky retry and LEA order retain
their existing algorithms. No CPU/engine replacement or new callback policy.

The native matrix checks 1,056 scenarios ten times, 25,400 complete ordered
rows and 212,984 row fields/pass. Six transport variants and 139 invalid
requests freeze 1,201 future bridge inputs. Every Thumb observation is an
actual native query, without output projection or cached flag. All 48
retained adapters freshly match 84,754 native/Rust cases; the isolated map
preserves recording source pins. Workspace fmt, locked offline all-target
check, warnings-denied Clippy, 791 tests and debug/release builds pass.

The initial 5,781-file dirty boundary is preserved through 5,778 unchanged
files and three exact documentation before-images. Production Rust, Cargo,
recordings, generated wrappers and historical proofs retain their bytes.
Source locks, researched native sources, pinned checkout, observer/dependency
DLLs and the source-aware gate tool are checked. Older verifiers are not
resealed. No new Rust bridge/diff/gate/benchmark/shadow or activation is
claimed. Await approval of this concrete plan before implementation.

| Current bounded unit | State | Evidence | Next action |
| --- | --- | --- | --- |
| Callback-scoped Thumb query/setter | Native planning complete; ADR-092 claim done | 1,056 scenarios, 1,201 frozen inputs, retained 84,754 cases | Approve callback-thumb-plan.md, then record/implement/gate one unit |

Owning lifecycle is already implemented. Active scoped reset/reselection,
donor CPU routing, BasicBlock simplification, segment arithmetic, ARM
execution/IR, solver and LLVM remain separate. Reproduce via
callback-thumb-planning/verify.py with isolated Python 3.14.6; phases are
native, workspace, retained, map, report. Load rust-anything next.

The following notes describe completed ADR-091 and earlier checkpoints.

ADR-091 implements the approved ADR-090 scoped physical-clear unit (done,
2026-11-24), claim `codex-callback-architecture-clear-2026-11-24`.
[Checkpoint](callback-architecture-clear-unit/CHECKPOINT.md) |
[Validation](callback-architecture-clear-integration/validation.json) |
[Audit](callback-architecture-clear-integration/AUDIT.md) |
[Measured map](callback-architecture-clear-integration/PORT_MAP.md).

The scoped clear_architecture delegate reuses the existing owning method.
CPU clear, engines, callbacks, cursor/storage and suppression retain their
algorithms and dependencies. All 809 new cases match, including 598 frozen
inputs with only the approved native-only exclusive-field projection.
Gate passes 12/12; four shadow modes have zero mismatches. Eight binding-free
tests and three verification tests pass. The 480 native scenarios repeat
ten times, checking 11,346 complete unprojected rows and 92,184 fields/pass.
Twenty-four additional JSON traps match. Exclusive tags use separate native
and real CPU-core evidence; scoped Thumb trace values cache actual owning
observations, with direct tests checking real post-dispatch state.

All 47 retained adapters freshly match 83,945 native/Rust cases. The map
contains 48 adapters and 84,754 cases with unchanged source pins. Workspace
fmt/check/Clippy, 791 tests and debug/release builds pass. The scenario
benchmark measures 170.595 us native versus 44.234 us Rust, 3.86x, including
JSON/projection/setup/observation and bridge costs; no direct-method, ARM
execution or application speed claim. The 5,671-file initial boundary is
preserved through 5,665 unchanged files and six exact before-images. Cargo
adds only the verification package. Frozen plans/recordings/generated files
and historical evidence retain their bytes; old verifiers are not resealed.

Use callback-architecture-clear-unit/verify.py with isolated Python 3.14.6 as
in CHECKPOINT.md. Phases: workspace, retained, unit, bench, report. Keep builds
and DLL-loaded phases separate. Stop after this completed unit. No source
activation or next-unit work. Reset/reselection, donor CPU-state replacement,
BasicBlock simplification, segment arithmetic, ARM execution/IR, solver and
LLVM remain separate. Load rust-anything next.

The following notes describe the frozen ADR-090 planning checkpoint.

ADR-090 scoped physical-architecture-clear planning is complete (2026-11-24),
claim `codex-callback-architecture-clear-plan-2026-11-24`.
[Concrete plan](callback-architecture-clear-plan.md) |
[Source contracts](research/callback-architecture-clear-contracts.md) |
[Validation](callback-architecture-clear-planning/validation.json) |
[Measured map](callback-architecture-clear-planning/PORT_MAP.md).

Propose one scoped clear_architecture delegate to the existing owning method,
preserving CPU/engine owners and callback anchors. The 480 native scenarios
repeat ten times; 598 future bridge inputs are frozen. All 47 retained
adapters freshly match 83,945 native/Rust cases; workspace checks and 780
tests pass. The 5,591-file initial boundary is retained through 5,588 unchanged
files and three exact documentation before-images. Production Rust, Cargo,
recordings and historical evidence retain their bytes. No new bridge or
Rust gate/benchmark/activation. Await approval of this concrete unit; reset,
reselection and CPU-state replacement remain separate. Load rust-anything.

The following notes describe the completed ADR-089 implementation checkpoint.

ADR-089 scoped-clear implementation is done (2026-11-24), claim
`codex-callback-clear-2026-11-24`.
[Checkpoint](callback-clear-unit/CHECKPOINT.md) |
[Validation](callback-clear-integration/validation.json) |
[Preservation audit](callback-clear-integration/AUDIT.md) |
[Measured adapter map](callback-clear-integration/PORT_MAP.md).

The scoped delegate implements the approved ADR-088 Rust-only active-clear
policy using the existing Rc cursor. Native owning-clear replay remains a
separate proof domain. Production dependencies and all previous evidence
retain their boundaries. This completes one unit; no original binding is
activated and no next unit has started. The unit table and continuation
section below record the current state. Load rust-anything next.

The following notes describe the completed ADR-088 planning checkpoint.

ADR-088 callback-clear planning is done (2026-11-24), claim
`codex-callback-clear-plan-2026-11-24`; implementation awaits approval.
[Concrete unit and explicit Rust policy](callback-clear-plan.md) |
[Native contracts](research/callback-clear-contracts.md) |
[Checkpoint validation](callback-clear-planning/validation.json) |
[Measured adapter map](callback-clear-planning/PORT_MAP.md).

The proposed scoped delegate reuses ADR-087's current-Rc traversal rule.
New native evidence covers owning clear only outside active traversal;
active scoped clear requires approval as a Rust-only extension. The unit
table below records current counts and state. All prior production, Cargo,
recordings and historical proofs are preserved. Load rust-anything and the
concrete plan before continuation; approval permits this one unit only.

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

ADR-083 completes the approved ADR-082 Context/scoped mode-controls unit,
claim `codex-callback-mode-2026-11-24` (done).
[Checkpoint](callback-mode-unit/CHECKPOINT.md) |
[Validation](callback-mode-integration/validation.json) |
[Preservation audit](callback-mode-integration/AUDIT.md) |
[Measured map](callback-mode-integration/PORT_MAP.md).

Owning clear_modes and scoped set_mode/clear_modes now share the existing
Modes owner, without architecture guards or new production dependencies.
Preserve immediate AST flag visibility, old nodes, selected owner/physical/
taint state, counters, callback order and committed failure/retry behavior.
Clear removes all flags, including the constructor's PC tracking default.

All 2,783 recorded cases match, including 2,572 frozen inputs; gate passes
12/12 and four shadow modes have no mismatches. Five new binding-free tests
and two verification tests pass. The unchanged native matrix repeats 2,500
scenarios ten times, checking 26,700 complete model rows and 227,000 fields
per pass. Twelve separate JSON traps also match native/Rust; verification
uses Python stdlib JSON for exact parsing, without a production dependency.

All 43 retained adapters freshly match 69,562 native/Rust cases. The map
has 44 adapters and 72,345 recorded cases with unchanged source pins.
Workspace fmt, locked offline all-target checks, warnings-denied Clippy,
747 tests, debug and release builds pass. The bridge-inclusive fixture
benchmark is 213.302 us native versus 71.440 us Rust, 2.99x; no direct mode
method, ARM execution or application speed claim is made.

The initial 4,933-file boundary is preserved through 4,927 unchanged files
and six exact approved before-images. Frozen planning, older work, recordings,
generated wrappers and historical evidence retain their bytes. Cargo adds
only the verification package. Use callback-mode-unit/verify.py with isolated
Python 3.14.6 as in CHECKPOINT.md; keep historical verification boundaries.

Stop at this completed unit. No source binding activation or next unit is
started. Nested/null callbacks, array/aligned read branches and full registry/
path/owner lifetime remain unmeasured here. Callback-list/Context lifecycle
mutation, CPU-state replacement, BasicBlock simplification, segment arithmetic,
ARM execution/IR, solver and LLVM remain separate. Load rust-anything next.

The following notes describe the preceding frozen ADR-082 planning checkpoint.

ADR-082 prepares the next bounded Context/scoped mode-controls plan after
ADR-081, claim `codex-callback-mode-plan-2026-11-24` (planning done).
[Concrete plan](callback-mode-plan.md) |
[Primary-source contracts](research/callback-mode-contracts.md) |
[Validation](callback-mode-planning/validation.json) |
[Measured map](callback-mode-planning/PORT_MAP.md).

Propose owning clear_modes and scoped set_mode/clear_modes, reusing the
shared Modes core without a new production dependency. Preserve immediate
shared flags/AST effects, old nodes, owner state, ID counters, callback order,
committed error prefixes and concrete retry suppression. Clearing removes
all flags, including the constructor-default PC_TRACKING_SYMBOLIC flag.

The native matrix freezes 2,500 scenarios with ten comparisons each,
26,700 completely modeled rows and 227,000 object fields per pass. Four
valid transport variants and 68 malformed requests give 2,572 future bridge
inputs. Nested/null callbacks, array/aligned read branches and full registry/
path/owner lifetime are not newly measured. Enclosing memory-write ARRAY/
STORE counters are modeled separately from allocation-free mode controls.

All 43 retained adapters freshly match 69,562 native/Rust cases with
unchanged recording source pins. Workspace fmt, locked offline all-target
check, warnings-denied Clippy, 740 tests and release build pass. The initial
4,855-file dirty boundary remains preserved through 4,852 unchanged files
and three exact documentation before-images. Production Rust, Cargo and
historical evidence are unchanged.

CPU-state replacement needs separate callback-owner routing/lifetime design:
native assignment copies donor callback pointers, and ARM32 assignment
preserves destination Thumb/IT state. See
[source constraints](research/concrete-state-contracts.md).

Use callback-mode-planning/build.py then verify.py with isolated Python
3.14.6 as in the plan. Phases: native, workspace, retained, map, report.
Stop for approval before bridge generation or production implementation;
no new Rust diff/gate, benchmark or source activation is claimed. Load
rust-anything on continuation; approval permits this one unit only.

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

ADR-077 completes the user-approved ADR-076 instruction memory allocation
unit, claim `codex-memory-allocation-2026-11-24` (done).
[Checkpoint](memory-allocation-unit/CHECKPOINT.md) |
[Validation](memory-allocation-integration/validation.json) |
[Preservation audit](memory-allocation-integration/AUDIT.md) |
[Measured map](memory-allocation-integration/PORT_MAP.md).

Context, its scoped callback API and the memory wrapper route now stage
aligned, descending byte, lazy ARRAY/STORE and final-original allocations
through callbacks. Preserve aligned nested-ID exclusion, consumed IDs,
weak local lifetimes, captured raw SET, failure prefixes and actual-tail
attachment. Production dependencies are unchanged.

All 5,443 new cases match; gate passes 12/12 and four shadow modes have
zero mismatches. Seven binding-free core tests and three verification tests
pass; 16 focused lifetime scenarios match all 244 frozen native rows.
All 40 retained adapters freshly match 54,210 native/Rust cases. The map
has 41 adapters and 59,653 cases; workspace validation, 722 tests, debug
and release builds pass. Fixture benchmark: 487.22 us native versus 280.70 us Rust, 1.74x including the bridge.

The 4,393-file initial boundary is preserved through 4,386 unchanged files
and seven exact before-images. The 64 array write-failure retry tails are
fixture-only reproductions; production automatic concretization remains
a separate callback-free path. Stop at this implementation checkpoint;
no original binding is activated and no next unit is started.

The following ADR-076 notes describe the preceding frozen planning checkpoint.

ADR-076 prepares the next bounded unit after ADR-075, claim
`codex-memory-allocation-plan-2026-11-24`: callback-aware instruction memory
allocation on Context, its scoped callback view and the memory wrapper route.
[Plan](memory-allocation-plan.md) |
[Research](research/memory-allocation-contracts.md) |
[Validation](memory-allocation-planning/validation.json) |
[Measured map](memory-allocation-planning/PORT_MAP.md).

The native observer freezes 5,232 inputs from 5,120 scenarios, four valid
transport variants and 108 malformed requests. Every scenario has ten fresh
deterministic comparisons; all 2,560 direct/wrapper pairs agree. The finite
model checks 129,168 explicit assertions over 375,744 rows per pass. Preserve
aligned attachment-start reset, descending byte callbacks, lazy array/index
behavior, implicit reads, captured raw SET, final-original allocation,
weak local ownership and first-error prefix state. Native zero-LEA AST
optimization can precede width validation; retain that conditional behavior.

The current measured map contains 40 retained adapters and 54,210 cases
with unchanged recording source pins. All 54,210 cases freshly match native
and Rust after rebuild. Workspace fmt, locked offline all-target check,
warnings-denied Clippy, 712 tests and release compilation pass.
Production Rust, Cargo files and
historical evidence remain unchanged. The initial 4,320-file boundary is
preserved through 4,317 unchanged files and three exact documentation
before-images. Stop for approval of the concrete plan before bridge
generation or production implementation. No new Rust diff, gate, benchmark,
shadow or source activation is claimed.

The following ADR-075 notes describe the preceding implementation checkpoint.

ADR-075 completes the user-approved ADR-074 callback-aware memory-area
symbolization unit, claim `codex-memory-area-symbolization-2026-11-24`.
[Implementation](memory-area-symbolization-unit/CHECKPOINT.md) |
[Validation](memory-area-symbolization-integration/validation.json) |
[Preservation audit](memory-area-symbolization-integration/AUDIT.md) |
[Measured map](memory-area-symbolization-integration/PORT_MAP.md).

Context and its scoped callback API now symbolize ascending fresh bytes
with empty aliases, releasing each result before the next read. Preserve
engine checks before empty ranges, u64 wraparound on both targets, mutable
operands, nested state, independently consumed IDs, suppression, immediate
weak expiry and first-error prefix effects. Reuse the current direct operation;
callback-free seeding and registry paths remain separate.

All 2,940 new cases match, including 2,729 frozen inputs; gate passes 12/12
and four shadow modes have zero mismatches. All 39 retained adapters freshly
match 51,270 native/Rust cases. The measured map contains 40 adapters and
54,210 cases. Workspace fmt, locked offline all-target check, warnings-denied
Clippy, 712 tests, debug and release builds pass. The bridge-inclusive fixture
benchmark is 668.48 us native versus 464.89 us Rust, 1.44x; this does not
measure ARM execution or application speed. The initial 4,224-file boundary
is preserved through 4,217 unchanged files and seven exact before-images.
Stop at this implementation checkpoint. No original binding is activated
and no subsequent unit is started.

The following ADR-074 notes describe the preceding frozen planning checkpoint.

ADR-074 completes the next bounded native plan after ADR-073, claim
`codex-memory-area-symbolization-plan-2026-11-24`: callback-aware memory-area
symbolization on Context and its scoped callback API.
[Plan](memory-area-symbolization-plan.md) |
[Validation](memory-area-symbolization-planning/validation.json) |
[Research](research/memory-area-symbolization-contracts.md) |
[Measured map](memory-area-symbolization-planning/PORT_MAP.md).

Propose an ascending fresh-byte wrapper around ADR-073's direct operation,
returning no variable collection. Preserve the engine check before empty
ranges, empty aliases, u64 wraparound, immediate result release, nested
effects, consumed IDs, concrete suppression and first-error prefix state.
Keep callback-free registry/seeding paths separate; no new production
dependency is needed.

The observer freezes 2,729 inputs from 2,626 scenarios, four valid JSON
variants and 99 malformed requests. Ten comparisons per scenario pass;
the finite model checks 323,682 explicit assertions per pass. A separate
validator checks 640 lifetime assertions across 192 existing scenarios.
All 39 retained adapters freshly match 51,270 native/Rust cases. Workspace
fmt, locked offline all-target check, warnings-denied Clippy, 703 tests and
release build pass. The initial 4,149-file boundary is preserved through
4,146 unchanged files and three exact documentation before-images.
Production Rust and previous evidence remain unchanged. Stop for approval
before bridge generation or implementation. No new Rust diff, gate,
benchmark, shadow or source activation is claimed.

The following ADR-073 notes describe the preceding implementation checkpoint.

ADR-073 completes the user-approved ADR-072 direct memory-symbolization unit,
claim `codex-memory-symbolization-2026-11-24`.
[Implementation](memory-symbolization-unit/CHECKPOINT.md) |
[Validation](memory-symbolization-integration/validation.json) |
[Preservation audit](memory-symbolization-integration/AUDIT.md) |
[Current measured map](memory-symbolization-integration/PORT_MAP.md).

ArmContext and scoped CallbackContext now symbolize mutable MemoryAccess
operands through callback-aware reads, early variable publication, one captured
raw write and staged aligned/array/descending-byte installation. Preserve the
pre-GET address/size snapshot, live operand metadata, callback-selected array
index width, consumed IDs, partial failures and weak AST-value lifetime.
The additive mutable-read registration shares the existing ordered callback
list while preserving its immutable API. Callback-free seeding stays separate.

All 3,819 new cases match, including 3,608 frozen planning inputs; gate passes
12/12 and all four shadow modes have zero mismatches. All 38 retained adapters
freshly match 47,451 native/Rust cases. The measured map contains 39 adapters
and 51,270 cases. Workspace fmt, locked offline all-target check,
warnings-denied Clippy, 703 tests, debug and release builds pass. The fixture
benchmark including the bridge is 497.46 us native versus 262.98 us Rust, 1.89x;
this does not measure ARM execution or application speed. The initial
4,049-file boundary is preserved through 4,041 unchanged files and eight exact
before-images. Stop at this implementation checkpoint. No original source
binding is activated and no subsequent unit is started.

The following ADR-072 notes describe the preceding frozen planning checkpoint.

ADR-072 completes the next bounded native plan after ADR-071, claim
`codex-memory-symbolization-plan-2026-11-24`: callback-aware direct single-access
memory symbolization across bitvector, aligned and array modes.
[Plan](memory-symbolization-plan.md) |
[Validation](memory-symbolization-planning/validation.json) |
[Research](research/memory-symbolization-contracts.md) |
[Current measured map](memory-symbolization-planning/PORT_MAP.md).

The main observer freezes 3,608 inputs from 3,520 scenarios, four valid JSON
variants and 84 malformed requests. Ten comparisons per scenario pass;
the finite model checks 179,472 explicit assertions per pass. A separate
256-scenario supplement covers ONLY_ON_SYMBOLIZED and actual LEA refresh;
another 32 scenarios cover callback-supplied array index widths.
All 38 retained adapters freshly match 47,451 native/Rust cases. Workspace
fmt, locked offline all-target check, warnings-denied Clippy, 690 tests and
release build pass. The initial 3,964-file boundary is preserved in 3,961
unchanged files and three exact documentation before-images. Production
Rust and previous evidence remain unchanged. Stop for approval before bridge
generation or implementation. No new Rust diff, gate, benchmark or source
activation is claimed.

The following notes describe the preceding implementation checkpoint.

ADR-071 completes the user-approved ADR-070 register-symbolization unit,
claim `codex-register-symbolization-2026-11-23`.
[Implementation](register-symbolization-unit/CHECKPOINT.md) |
[Validation](register-symbolization-integration/validation.json) |
[Preservation audit](register-symbolization-integration/AUDIT.md) |
[Current measured map](register-symbolization-integration/PORT_MAP.md).

Context and its scoped callback view now symbolize registers through variable
publication, preservation reads, the first raw write, staged expression
allocation, canonical assignment and the second raw write. Keep the insertion
root through return, nested counter/state effects, failure suppression and
independent variable/AST weak lifetimes. Callback-free seeding stays separate.
The shared value updater reports caller-held mutable variable borrows explicitly.

All 1,659 new cases match, including 1,448 frozen inputs; gate passes 12/12 and
four shadow modes have zero mismatches. All 37 retained adapters freshly match
45,792 native/Rust cases. The map contains 38 adapters and 47,451 cases.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
690 tests, debug modules and release build pass. The bridge-inclusive fixture
benchmark is 201.91 us native versus 30.92 us Rust, 6.53x. The initial 3,766-file
boundary is preserved through 3,759 unchanged artifacts and seven before-images.
Stop at this implementation checkpoint. No source activation or subsequent
unit is performed; memory symbolization and other allocation paths remain
separate plans and checkpoints.

The following ADR-070 notes describe the preceding frozen planning checkpoint.

ADR-070 completes the next bounded native plan after ADR-069, claim
`codex-register-symbolization-plan-2026-11-23`: callback-aware register
symbolization through the Context and scoped callback API.
[Concrete plan](register-symbolization-plan.md) |
[Validation](register-symbolization-planning/validation.json) |
[Research](research/register-symbolization-contracts.md) |
[Current measured map](register-symbolization-planning/PORT_MAP.md).

The observer freezes 1,448 inputs from 1,368 scenarios, four valid JSON
variants and 76 invalid requests. Ten native comparisons per scenario pass;
the finite model checks 74,992 explicit assertions per pass. All 37 retained
adapters freshly match 45,792 native/Rust cases. Workspace fmt, locked offline
all-target check, warnings-denied Clippy, 676 tests and release build pass.
The initial 3,743-file boundary is preserved through 3,740 unchanged files
and three documentation before-images. Production Rust and previous evidence
are unchanged. Stop for approval before bridge generation or implementation.
No new Rust diff, gate, benchmark or source activation is claimed.

The following ADR-069 notes describe the preceding implementation checkpoint.

ADR-069 completes the user-approved ADR-068 instruction register allocation
unit, claim `codex-register-allocation-2026-11-23`.
[Implementation](register-allocation-unit/CHECKPOINT.md) |
[Validation](register-allocation-integration/validation.json) |
[Preservation audit](register-allocation-integration/AUDIT.md) |
[Current measured map](register-allocation-integration/PORT_MAP.md).

The bridge matches 1,361/1,361 cases, gate 12/12 and four shadow modes with
zero mismatches. All 36 retained adapters freshly match 44,431 native/Rust
cases; the map contains 37 adapters and 45,792 cases. Workspace format,
locked offline all-target check, warnings-denied Clippy, 676 tests, debug
modules and release build pass. The bridge-inclusive fixture benchmark is
167.98 us native versus 18.53 us Rust, 9.07x. No source binding was activated
and no next unit was started. Stop at this implementation checkpoint.

The following ADR-068 notes describe the preceding frozen planning checkpoint.

ADR-068 completes the next bounded native plan, claim
`codex-register-allocation-plan-2026-11-23`: callback-aware instruction register
allocation and the existing OperandWrapper register route.
[Concrete plan](register-allocation-plan.md) |
[Validation](register-allocation-planning/validation.json) |
[Research](research/register-allocation-contracts.md) |
[Current measured map](register-allocation-planning/PORT_MAP.md).

The observer freezes 1,150 inputs from 1,080 scenarios, four valid transport
variants and 66 invalid requests. Ten comparisons per scenario pass; the
finite model checks 32,876 explicit assertions per pass. All 36 retained
adapters freshly match 44,431 native/Rust cases. Workspace format, locked
offline all-target check, warnings-denied Clippy, 666 tests and release build
pass. Production Rust and existing evidence remain unchanged; stop for
approval before bridge generation or production implementation. Register
symbolization and other implicit allocation paths remain separate.

ADR-067 completes implementation of the approved ADR-066 callback-aware
symbolic-expression allocation unit. [Implementation](symbolic-allocation-unit/IMPLEMENTATION_STATUS.md) |
[Validation](symbolic-allocation-integration/validation.json) |
[Preservation audit](symbolic-allocation-integration/AUDIT.md) |
[Measured map](symbolic-allocation-integration/PORT_MAP.md).

The implementation bridge matches 325/325 cases and all four shadow modes
replay 325 cases with zero mismatches. All 35 retained adapters match 44,106
cases. The source-aware bridge gate passes 12/12. Workspace format, locked
offline all-target check, warnings-denied Clippy, 666 tests and release build
pass. The bridge-inclusive scenario benchmark measures 81.25x. The scope
remains generic volatile creation and instruction-associated volatile
creation. No source activation or next unit was performed.

Claim `codex-symbolic-simplification-2026-11-23` completes the approved
ADR-064 direct solver-free AST simplification and explicit symbolic callback
dispatch unit under ADR-065. [Implementation](symbolic-simplification-unit/CHECKPOINT.md) |
[Validation](symbolic-simplification-unit/validation.json) |
[Preservation audit](symbolic-simplification-integration/AUDIT.md).

All 765 new cases match exactly, including all 554 frozen inputs. Each of four
shadow modes reproduces every case with zero mismatches; the new and all 34
retained gates pass 12/12. All 43,341 retained cases freshly match native code
and rebuilt Rust. The current map contains 35 adapters and 44,106 exact cases.
Workspace format, locked offline all-target check, Clippy with warnings denied,
660 tests, debug modules and release build pass.

The bridge-inclusive fixture benchmark is 133.80 us native versus 44.48 us Rust,
3.01x. Tool verdict: Ship it: every function is faster in Rust, call included.
This measures serialized fixture calls, transport and printing; it does not
measure ARM execution or whole-application speed.

Production reuses the existing graph, registry and scoped callback view.
FIFO edge-occurrence traversal preserves returned owners, native mutation and
error timing, width boundaries and unsuppressed symbolic reentry. Explicit
dispatch visits only its root. Existing expression allocation remains
callback-free. Adding the fifth public `CallbackKind` requires downstream
exhaustive matches to handle the new variant.

The initial 2,743-file boundary is preserved through 2,734 unchanged files and
nine exact before-images. All 39 source-lock entries, frozen evidence,
generated wrappers and existing dirty work remain preserved. The root
manifest/lockfile add only this verification bridge; production dependencies
are unchanged. Stop at this implementation checkpoint.

The following ADR-064 notes describe the preceding frozen planning checkpoint.

Claim `codex-symbolic-simplification-plan-2026-11-23` completes the ADR-064
native plan for direct solver-free AST simplification and explicit symbolic
callback dispatch. [Plan](symbolic-simplification-plan.md) |
[Validation](symbolic-simplification-planning/validation.json) |
[Research](research/symbolic-simplification-contracts.md).

The observer checks 400 scenarios ten times identically: 554 frozen inputs,
33,678 invariant/modeled-field checks, 7,414 non-printer rows and 1,014 exact
printer rows per pass. All 34 retained adapters freshly match 43,341 native/Rust
cases. Workspace format, locked offline check, Clippy, 647 tests, debug modules
and release build pass. The baseline preserves 2,668 prior files in place and
three documentation before-images; all 39 source-lock entries remain checked.
No production change, new bridge, Rust diff, gate or benchmark is claimed.
Stop at this concrete planning checkpoint before implementation. Automatic
expression allocation callbacks remain a later unit.

The following ADR-063 notes describe the preceding implementation checkpoint.

Claim `codex-instruction-memory-write-2026-11-23` completes the approved
ADR-062 instruction-associated memory creation and complete OperandWrapper
dispatch unit under ADR-063. [Implementation](instruction-memory-write-unit/CHECKPOINT.md) |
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

The boundary preserves 2,575 prior files, twelve exact before-images and all
39 source-lock entries. Existing dirty work and all frozen evidence remain
preserved. No source activation or subsequent unit was performed. Stop at this
implementation checkpoint.

Historical claim `codex-instruction-memory-write-plan-2026-11-23` completed
the [frozen ADR-062 plan](instruction-memory-write-plan.md), now implemented above.

Claim `codex-instruction-expression-2026-11-23` completes the approved ADR-060
register/volatile creation and live-ID attachment unit under ADR-061.
[Implementation](instruction-expression-unit/CHECKPOINT.md) |
[Validation](instruction-expression-unit/validation.json) |
[Preservation audit](instruction-expression-integration/AUDIT.md).

All 1,221 new cases match exactly, including all 1,010 frozen inputs. Both
unchanged observers check 784 scenarios ten times, 23,653 invariant assertions,
8,274 semantic rows and 6,018 exact printer rows per pass. Four shadow modes
each match 1,221 calls; all 33 gates pass 12/12. All 40,479 retained native/Rust
cases pass. Locked offline workspace checks, Clippy, 635 tests and release
compilation pass. The fixture/bridge benchmark is 139.22 us native versus 16.96 us Rust, 8.21x.
The baseline preserves 2,433 prior files and eight approved before-images,
including dirty work and all frozen planning evidence. No source activation
or next unit was performed. Stop at this implementation checkpoint.

Historical claim `codex-instruction-expression-plan-2026-11-23` completed the
[frozen ADR-060 plan](instruction-expression-plan.md), now implemented above.

Claim `codex-instruction-read-2026-11-23` completes the approved instruction-aware
ARM operand AST read unit under ADR-059. The existing binding-free registry,
Context and scoped callback view now record completed inputs and loads while
preserving old-address memory projection and partial failures.
[Implementation](instruction-read-unit/CHECKPOINT.md) |
[Validation](instruction-read-unit/validation.json) |
[Preservation audit](instruction-read-integration/AUDIT.md).

All 1,514 new cases match exactly, including the 1,303 frozen inputs. Four
shadow modes each match 1,514 calls with zero mismatches; all 32 gates pass
12/12. The 31 retained adapters freshly match 38,965 native/Rust cases.
Locked offline workspace checks, Clippy, 623 tests and release compilation
pass. The fixture/bridge benchmark is 203.48 us native versus 76.70 us Rust,
2.65x; it does not measure instruction execution. Prior dirty work and all
frozen planning evidence remain preserved. Stop at this implementation checkpoint.

Historical claim `codex-instruction-read-plan-2026-11-23` completed native planning for
the next single unit under ADR-058: instruction-aware ARM operand AST reads
and their access effects. [Concrete plan](instruction-read-plan.md) |
[Validation](instruction-read-planning/validation.json) |
[Research](research/instruction-read-contracts.md). The two native fixtures
check 1,124 scenarios ten times each, plus four valid transport variants and
175 invalid requests: 1,303 frozen inputs. Independent models check 6,263
semantic rows and preserve 3,366 three-printer rows per pass. The planning
evidence remains frozen; the user approved implementation under ADR-059. Existing dirty work and frozen checkpoints are preserved.
All 31 retained adapters freshly match all 38,965 native/Rust cases. Locked
offline workspace checks, Clippy, 614 tests and release compilation pass.

Claim `codex-operand-ast-2026-11-23` completes the approved decorated
ARM operand AST unit under ADR-057. The existing binding-free registry and
Context now apply register/immediate decorations and share this path with
LEA base/index reads. [Implementation](operand-ast-unit/CHECKPOINT.md) |
[Validation](operand-ast-unit/validation.json) |
[Preservation audit](operand-ast-integration/AUDIT.md).

All 4,917 new cases match exactly. Four shadow modes each match all 4,917
calls with zero mismatches; all 31 gates pass 12/12. The thirty retained
adapters freshly match all 34,048 native/Rust cases. Locked offline workspace
checks, Clippy, 614 tests, debug module builds and release compilation pass.
The fixture benchmark measures 173.93 us native versus 21.07 us Rust, 8.26x
including Python/JSON/printing and the bridge, not instruction execution.
The frozen [ADR-056 planning evidence](operand-ast-planning/validation.json)
and [approved plan](operand-ast-plan.md) remain unchanged.

Claim `codex-context-lea-2026-11-23` implements the approved Context LEA and
memory-read callback refresh unit under ADR-055.
[Implementation](context-lea-unit/README.md) |
[Validation](context-lea-unit/validation.json) |
[Preservation audit](context-lea-integration/README.md)

The 471 new cases match exactly, including all 260 frozen inputs. Four
shadow modes each pass 471 cases with zero mismatches. All 29 retained
adapters match 33,577 native and Rust cases, and all thirty gates pass 12/12.
The existing binding-free Context and symbolic registry own the implementation.
Locked offline workspace checks pass with 604 tests and a release build.
The observer benchmark is 81.26 us native versus 7.39 us Rust, 10.99x,
including Python, JSON, fixture setup and the bridge.

Claim `codex-context-lea-plan-2026-11-23` completes the native planning
checkpoint under ADR-054 for Context LEA initialization and memory-read
callback refresh. The [single proposed unit](context-lea-plan.md) extends the
existing Context and symbolic registry. [Validation](context-lea-planning/validation.json)
records 216 scenarios, four valid transport cases and 40 invalid requests,
ten identical native executions each, plus all 33,577 retained cases exact
in native code and Rust and 600 workspace tests. The pinned oracle and 21
native verification projects were rebuilt for the relocated checkout using
an isolated Python 3.14.6 runtime. No production Rust or new bridge changed.
This planning evidence remains frozen; ADR-055 implements the approved unit.

Claim `codex-context-callback-2026-11-22` implements ARM32/AArch64 Context
lifecycle and direct concrete callbacks under ADR-053.
[Implementation](context-callback-unit/README.md) |
[Validation](context-callback-unit/validation.json)

Claim `codex-context-callback-plan-2026-11-22` completes the native
planning checkpoint under ADR-052. [ARM Context proposal](context-callback-plan.md) |
[Validation](context-callback-planning/validation.json)

Claim `codex-taint-engine-copy-2026-11-22` implements the approved single
ARM32/AArch64 TaintEngine copy/assignment unit under ADR-051.
The existing binding-free engine now provides `Clone` and `assign_from`;
membership containers are independent and modes share the source handle.
CPU and registry dependencies stay explicit: construction uses the source
CPU, assignment retains the receiving CPU, and both use the source registry.
[Implementation](taint-engine-copy-unit/README.md) |
[Validation](taint-engine-copy-unit/validation.json)

The new adapter matches 416/416 cases and the 27 retained adapters match
32,708 native/Rust cases. All 21 affected gates pass 12/12, four shadow modes
have zero mismatches and locked workspace checks pass with 597 tests.
The bridge/JSON/fixture benchmark is 3.93x; it does not measure typed-core
copying or ARM instruction execution.

Historical claim `codex-taint-engine-copy-plan-2026-11-22` completes the native planning
checkpoint under ADR-050. The [single proposed unit](taint-engine-copy-plan.md)
preserves independent taint sets, shared source modes, source symbolic-registry
adoption and the native distinction between copied and assigned CPU references.
[Validation](taint-engine-copy-planning/validation.json): 180 scenarios ten
times each, 13,564 assertions per pass, 25 invalid requests and all 32,708
retained cases exact in native code and Rust. The user approved implementation
under ADR-051; the original plan and native evidence remain frozen.

Claim `codex-taint-engine-2026-11-22` implements the approved direct ARM
TaintEngine unit under ADR-049. [Implementation](taint-engine-unit/README.md) ·
[Validation](taint-engine-unit/validation.json)

Claim `codex-taint-engine-plan-2026-11-22` completes the native planning
checkpoint under ADR-048. The [TaintEngine proposal](taint-engine-plan.md)
covers direct ARM32/AArch64 operations on the shared symbolic graph.
[Validation](taint-engine-planning/validation.json)

Claim `codex-symbolic-memory-area-2026-11-22` completes the user-approved
memory-area implementation under ADR-047.
[Implementation](symbolic-memory-area-unit/README.md) and
[validation](symbolic-memory-area-unit/validation.json) record 493/493 new
cases, 31,541 retained cases exact in native code and Rust, nineteen affected
gates 12/12 and four shadow modes with zero mismatches. The existing registry
now exposes arbitrary-length area symbolization/reads, u32 range queries and
explicit byte/access concretization array flags on both ARM CPUs.
All 585 workspace tests and locked fmt/check/clippy/release checks pass.
The final adapter benchmark is 1.19x; an earlier 483-case run was 0.98x, so
these bridge-inclusive observations do not establish stable core acceleration.
[ADR-046's native plan](symbolic-memory-area-plan.md) and its
[validation](symbolic-memory-area-planning/validation.json) remain historical:
250 scenarios ten times each, 1,210 rows and 11,810 independent assertions per
pass, plus 22 invalid requests. Their preimplementation baseline is frozen.

Claim `codex-symbolic-engine-copy-2026-11-22` is complete under ADR-045.
[Implementation](symbolic-engine-copy-unit/README.md) and
[validation](symbolic-engine-copy-unit/validation.json) record 254/254 new
cases, 31,287 retained cases exact in native code and Rust, all 25 gates 12/12,
four shadow modes, 575 workspace tests and a 2.00x bridge-inclusive benchmark.
Copy construction shares the current array; explicit assignment retains the
destination root while adopting the source's other state. The approved
[ADR-044 native plan](symbolic-engine-copy-plan.md) is preserved.

Claim `codex-symbolic-register-2026-11-22` is complete (2026-11-22), ADR-034.
The shared Rust graph now implements the approved SymbolicEngine registry and
bounded ARM32/AArch64 register state.
Claim `codex-symbolic-memory-plan-2026-11-22` is complete (2026-11-22), ADR-035.
ADR-036 implements the recorded contract for byte memory and aligned reads.
Claim `codex-symbolic-array-memory-plan-2026-11-22` is complete (2026-11-22),
ADR-037. The user approved its fixed-address MEMORY_ARRAY implementation.
Claim `codex-symbolic-array-memory-2026-11-22` is complete under ADR-038.
[Implementation and validation](symbolic-array-memory-integration/README.md)
record 377/377 new cases, 30,221 retained exact cases, seventeen gates 12/12,
549 workspace tests and a 1.31x bridge-inclusive benchmark.
Claim `codex-symbolic-address-2026-11-22` is complete under ADR-039.
[Implementation and validation](symbolic-address-integration/README.md)
record 219/219 new cases, 30,221 retained exact cases, eighteen gates 12/12,
551 workspace tests and a 2.26x bridge-inclusive benchmark.
Claim `codex-symbolic-register-removal-2026-11-22` is complete under ADR-043.
[Implementation and validation](symbolic-register-removal-unit/README.md)
record 224/224 new cases, 31,063 retained exact cases, sixteen affected gates,
four passing shadow modes, 555 workspace tests and a 6.14x bridge-inclusive benchmark.

The target is a Rust library for Triton's ARM architecture implementation: ARM32 and AArch64. x86 and RISC-V execution is excluded. [ADR-005](DECISIONS.md) expands the target to include the dependencies needed for faithful ARM instruction execution. The user approved [semantics-plan.md](semantics-plan.md) and its first unit in ADR-006. Numeric values, CPU integration, shared architecture values and the concrete CPU facade reached ADR-008 through ADR-012. ADR-013 completed AST/expression design; leaf integration completed under ADR-014. ADR-015 completed the concrete AST/reference adapter and coverage plan. [ADR-016](DECISIONS.md) completes the bounded six-kind AST/reference foundation. ADR-017 completed the [scalar bitvector adapter and implementation plan](ast-bitvector-plan.md); ADR-018 and claim codex-ast-bitvector-2026-11-21 complete the 17-kind Rust extension.

ADR-019 completes the [seven-kind transform plan](ast-transform-plan.md) and
native coverage checkpoint. The user's rust-anything continuation approves
the concrete seven-kind implementation and wrapped-positive width domain.
Claim `codex-ast-transform-2026-11-21` is completed under ADR-020; the shared
graph now supports 30 kinds. The user's next rust-anything continuation starts
the bounded comparison/logical/ITE native planning checkpoint. Claim
`codex-ast-predicate-plan-2026-11-21` completes that planning work under ADR-021;
the user's rust-anything continuation approves the [sixteen-kind plan](ast-predicate-plan.md), including ITE validation bypass. Claim `codex-ast-predicate-2026-11-21` is completed under ADR-022; the shared production graph now has 46 kinds. The next rust-anything continuation completes the [six-kind non-array statement/binding plan](ast-statement-plan.md) under ADR-023; claim `codex-ast-statement-plan-2026-11-21` is complete. The user explicitly approved implementation; claim `codex-ast-statement-2026-11-21` completes that six-kind extension under ADR-024, giving the shared production graph all 52 non-array kinds. ADR-025 and claim `codex-ast-array-2026-11-21` add ARRAY/SELECT/STORE and array declarations to this graph, for 55 node kinds.

| Unit | State | Evidence | Next step |
| --- | --- | --- | --- |
| Callback-scoped physical architecture clear implementation | Done (2026-11-24), ADR-091; claim `codex-callback-architecture-clear-2026-11-24` | [Checkpoint](callback-architecture-clear-unit/CHECKPOINT.md), [validation](callback-architecture-clear-integration/validation.json): 809 exact cases, gate 12/12, four clean shadows, 84,754 total cases and 791 workspace tests | Stop after this completed approved unit |
| Callback-scoped physical architecture clear native plan | Planning done (2026-11-24), ADR-090; claim `codex-callback-architecture-clear-plan-2026-11-24` | [Concrete plan](callback-architecture-clear-plan.md), [validation](callback-architecture-clear-planning/validation.json): 480 native scenarios, 598 frozen inputs, 83,945 retained exact cases and 780 workspace tests | Approved and implemented under ADR-091; frozen planning preserved |
| Callback-scoped clear implementation | Done (2026-11-24), ADR-089; claim `codex-callback-clear-2026-11-24` | [Checkpoint](callback-clear-unit/CHECKPOINT.md), [validation](callback-clear-integration/validation.json): 3,500 exact idle cases, gate 12/12, four clean shadows, nine Rust-only policy tests; 83,945 total cases, 780 workspace tests | Stop after this unit; active clear has no native parity claim |
| Callback clearing native plan and scoped Rust policy | Planning done (2026-11-24), ADR-088; claim `codex-callback-clear-plan-2026-11-24` | [Concrete plan](callback-clear-plan.md), [validation](callback-clear-planning/validation.json): 3,200 idle native scenarios, 3,289 frozen inputs, 80,445 retained exact cases | Approved and implemented under ADR-089; frozen planning preserved |
| Callback-scoped removal implementation | Done (2026-11-24), ADR-087 | [Checkpoint](callback-removal-unit/CHECKPOINT.md): 4,685 exact cases, gate 12/12, four shadow modes; map 46 adapters/80,445 cases | Retained; active erasure extension has no native parity claim |
| Callback-scoped registration implementation | Done (2026-11-24), ADR-085 | [Checkpoint](callback-registration-unit/CHECKPOINT.md): 3,415 exact cases, gate 12/12, four shadow modes | Retained |
| Context/scoped mode-controls implementation | Done (2026-11-24), ADR-083 | [Checkpoint](callback-mode-unit/CHECKPOINT.md): 2,783 exact cases, gate 12/12, four shadow modes | Retained |
| Memory concretization allocation implementation | Done (2026-11-24), ADR-079; claim `codex-memory-concretization-2026-11-24` | [Checkpoint](memory-concretization-unit/CHECKPOINT.md), [validation](memory-concretization-integration/validation.json): 7,461 exact cases, gate 12/12, four shadow modes, 520 lifetime rows, 59,653 retained cases, 732 tests, fixture bench 1.33x | Stop at implementation checkpoint |
| Memory concretization allocation native plan | Planning complete (2026-11-24), ADR-078; claim `codex-memory-concretization-plan-2026-11-24` | [Concrete plan](memory-concretization-plan.md), [validation](memory-concretization-planning/validation.json): 7,136 native scenarios, ten comparisons each, 155,304 explicit assertions/pass, 7,250 frozen inputs, 59,653 retained native/Rust cases | Approval before bridge generation and production implementation |
| AArch64 CPU, registers, disassembler | Done; shared properties integrated (2026-11-21) | [aarch64-unit](aarch64-unit/README.md), 201/201 scenarios, 10 Rust tests, gate 12/12 | Integration checkpoint |
| ARM32 CPU, registers, disassembler | Done; shared properties integrated (2026-11-21) | [arm32-unit](arm32-unit/README.md), 802/802 scenarios, 8 native cases, 11 Rust tests, gate 12/12 | Integration checkpoint |
| Shared ARM operand properties | Done (2026-11-21). All 12 gate checks pass | [arm-operands-unit](arm-operands-unit/README.md), 1,815/1,815 scenarios, 8 Rust tests | Reused through the binding-free [core target](arm-operands-core/README.md) |
| Adopt shared operand properties in CPU decoder conversions | Done (2026-11-21) | [Integration validation](decoder-properties/README.md): all three gates 12/12, 29 Rust tests, full-corpus shadows match | Wait at integration checkpoint |
| ARM execution dependency planning | Done; plan approved (2026-11-21), ADR-006 | [Source inventory and oracle probes](semantics-plan.md), [AST research](research/arm-semantics-ast.md), [engine research](research/arm-semantics-engines.md) | First unit completed |
| SymbolicVariable metadata | Done (2026-11-21), ADR-006 | [Unit checkpoint](symbolic-variable-unit/README.md): 2,392/2,392 cases, gate 12/12, five Rust tests; Modes checkpoint retains the corpus | Retained |
| Modes flag storage | Done (2026-11-21), ADR-007 | [Unit checkpoint](modes-unit/README.md): 4,707/4,707 cases, all 4,096 subsets, gate 12/12, four Rust tests; workspace 38/38 | Wait at checkpoint |
| Numeric value contract | Done (2026-11-21), ADR-008 | [Numeric checkpoint](numeric-unit/README.md): 3,409/3,409 cases, all 512 widths, gate 12/12; workspace 43/43 | Retained; graph composition remains later AST work |
| Plain CPU library integration | Done (2026-11-21), ADR-009; claim codex-cpu-core-2026-11-21 completed | [Checkpoint](cpu-integration/README.md): both targets link together, 1,003 core corpus replays, three gates 12/12, workspace 48/48, zero shadow mismatches | Retained; shared typed operands follow |
| Shared architecture value types | Done (2026-11-21), ADR-010; claim codex-architecture-values-2026-11-21 completed | [Checkpoint](architecture-values-unit/README.md): 2,049/2,049 cases, 14 native error messages, gate 12/12, workspace 53/53 | Retained; binding-free target and CPU metadata boundary follow |
| Shared typed CPU metadata boundary | Done (2026-11-21), ADR-011; claim codex-value-integration-2026-11-21 completed | [Checkpoint](value-integration/README.md): 1,038 native metadata observations, four gates 12/12, workspace 57/57, seven corpora retained | Binding-free value target and both CPU RegisterSource implementations verified |
| Concrete CPU facade / typed decoder adoption | Done (2026-11-21), ADR-012 | [Checkpoint and validation](concrete-cpu-unit/README.md): 2,131/2,131 cases, gate 12/12, 64 workspace tests, zero shadow mismatches | Retained; AST graph design follows as a separately approved unit |
| AST / expression ownership design | Design checkpoint complete (2026-11-21), ADR-013; no Rust graph port | [Concrete plan](ast-plan.md), [validation](ast-planning/validation.json): 10 Python scenarios, 16 native assertions and six lifetime tests, twice each; historical 163-artifact baseline retained | First leaf integration completed under ADR-014 |
| Binding-free numeric / modes / variable targets | Done (2026-11-21), ADR-014; claim codex-semantics-leaves-2026-11-21 completed | [Checkpoint](semantics-leaves-integration/README.md): three gates 12/12, 10,508/10,508 retained cases, 9,530 typed consumer scenarios, 68 workspace tests, zero shadow mismatches | Pure targets share existing implementations; AST graph remains open |
| AST / reference foundation adapter and coverage | Planning checkpoint done (2026-11-21), ADR-015; claim codex-ast-foundation-plan-2026-11-21 completed | [Plan](ast-foundation-plan.md), [validation](ast-foundation-planning/validation.json): 662 native scenarios twice, 32 errors, 60 isolated depth probes and six native lifetime tests twice | Preserved as reference evidence |
| AST / expressions / shared architecture data | Done for six-kind foundation (2026-11-21); claim codex-ast-foundation-2026-11-21, ADR-016 | [Foundation checkpoint](ast-foundation-unit/README.md): 879/879 exact diff, gate 12/12, binding-free consumer, shadow replay zero mismatches | Retained; scalar operator plan follows |
| Scalar bitvector AST adapter and coverage plan | Planning checkpoint done (2026-11-21), ADR-017; claim codex-ast-bitvector-plan-2026-11-21 completed | [Plan](ast-bitvector-plan.md), [validation](ast-bitvector-planning/validation.json): 2,137 native scenarios twice, 17 kinds, all 512 widths, three printers, 31 reachable init errors; old 879 cases revalidated | Approve the concrete graph extension and raw numeric boundary before Rust implementation |
| Scalar bitvector AST implementation | Done (2026-11-21), ADR-018; claim codex-ast-bitvector-2026-11-21 completed | [Checkpoint](ast-bitvector-integration/README.md): 3,227/3,227 exact cases, three gates 12/12, 20,000-depth pure consumer on 256 KiB, all shadow modes, locked workspace; bridge bench 0.83x | Retained; transform-family planning completed under ADR-019 |
| Bitvector transform AST adapter and coverage plan | Planning checkpoint done (2026-11-21), ADR-019; claim codex-ast-transform-plan-2026-11-21 completed | [Plan](ast-transform-plan.md), [validation](ast-transform-planning/validation.json): 1,870 native scenarios twice, 75,817 operations per run, 20 original methods, 13 reachable selected init errors, 4,106 prior cases revalidated | Historical evidence preserved; implementation completed under ADR-020 |
| Bitvector transform AST implementation | Done (2026-11-21), ADR-020; claim codex-ast-transform-2026-11-21 completed | [Checkpoint](ast-transform-integration/README.md): 2,081/2,081 exact cases, four gates 12/12, 20,000 transforms on 256 KiB, standalone consumer, all shadow modes, 119 workspace tests; bridge bench 1.46x | Wait at checkpoint before planning another graph family |
| Comparison / logical / ITE AST adapter and coverage plan | Planning checkpoint done (2026-11-21), ADR-021; claim `codex-ast-predicate-plan-2026-11-21` completed | [Plan](ast-predicate-plan.md), [validation](ast-predicate-planning/validation.json): 1,341 scenarios, 174,142 operations per run, ten exact native executions each; 35 selected errors, 6,187 prior cases retained | Historical evidence preserved; implementation completed under ADR-022 |
| Comparison / logical / ITE AST implementation | Done (2026-11-21), ADR-022; claim `codex-ast-predicate-2026-11-21` completed | [Checkpoint](ast-predicate-integration/README.md): 1,554/1,554 exact cases, five gates 12/12, 46-kind pure consumer, 20,000 mixed nodes on 256 KiB, all shadow modes, 165 workspace tests; bridge bench 1.18x | Stop at checkpoint before planning another graph family |
| Non-array statement / binding AST adapter and coverage plan | Planning checkpoint done (2026-11-21), ADR-023; claim `codex-ast-statement-plan-2026-11-21` completed | [Plan](ast-statement-plan.md), [validation](ast-statement-planning/validation.json): 783 scenarios ten times each, 39,574 operations per run, ten init errors and three printer sites, 1,032 independent queries, 7,741 prior cases retained | Historical planning evidence preserved; implementation approved and completed under ADR-024 |
| Non-array statement / binding AST implementation | Done (2026-11-21), ADR-024; claim `codex-ast-statement-2026-11-21` completed | [Checkpoint](ast-statement-integration/README.md): 994 new exact cases, six gates 12/12, all-52-kind pure consumer, 20,000 mixed nodes on 256 KiB, six full shadow corpora, 222 workspace tests; bridge bench 1.12x | Stop at this implementation checkpoint |
| ARRAY/SELECT/STORE AST implementation | Done (2026-11-21), ADR-025; claim `codex-ast-array-2026-11-21` completed | [Checkpoint](ast-array-integration/README.md): 166/166 exact cases, gate 12/12, binding-free array consumer, shadow 166/166 with zero mismatches, locked workspace checks; bridge bench 1.78x | Stop at this implementation checkpoint |
| PathConstraint value-object native adapter and coverage plan | Native planning done (2026-11-21), ADR-026; claim `codex-path-constraint-plan-2026-11-21` completed | [Plan](path-constraint-plan.md), [validation](path-constraint-planning/validation.json): 662 scenarios ten times each, 8,270 operations/run, all 55 AST kinds in three printers, five native errors, five original getter methods twice, 8,901 retained AST cases exact | Historical native evidence retained; implementation approved and completed under ADR-027 |
| PathConstraint value-object implementation | Done (2026-11-21), ADR-027; claim `codex-path-constraint-2026-11-21` completed | [Checkpoint](path-constraint-integration/README.md), [validation](path-constraint-integration/validation.json): 891/891 new cases, eight gates 12/12, 12,310 retained exact cases, 40 shadow mode runs with zero mismatches, 330 workspace tests, pure typed consumer and three 20,000-deep releases on 256 KiB; bridge benchmark 1.97x | Stop at this implementation checkpoint |
| PathManager native contract and coverage plan | Planning checkpoint complete (2026-11-22), ADR-030 | [Plan](path-manager-plan.md), [native research](research/path-manager-contracts.md), [validation](path-manager-planning/validation.json): 67 native scenarios ten times each, 1,514 operations/run, 9 exact native errors, 11,037 retained cases exact | Historical native evidence retained; implementation completed under ADR-031 |
| PathManager implementation | Done (2026-11-22), ADR-031; claim `codex-path-manager-2026-11-22` completed | [Checkpoint](path-manager-integration/README.md), [validation](path-manager-integration/validation.json): 278/278 new cases, all 16 retained facades rebuilt and 28,543/28,543 exact, nine direct gates 12/12, four shadow modes with zero mismatches, 474 workspace tests plus two typed-consumer tests; bridge benchmark 1.32x | Stop at this implementation checkpoint |
| SymbolicEngine registry contract and coverage plan | Native planning complete (2026-11-22), ADR-032 | [Plan](symbolic-registry-plan.md), [validation](symbolic-registry-planning/validation.json) with 528 native scenarios ten times each, 5,964 operations per run, 18 exact errors and 11,315 prior cases exact | Implemented under ADR-033 |
| SymbolicEngine registry | Done (2026-11-22), ADR-033 | [Checkpoint](symbolic-registry-integration/README.md), [validation](symbolic-registry-integration/validation.json) with 739 new exact cases, 28,821 retained cases, 12/12 gate checks and 520 workspace tests | Registry available through the binding-free AST core |
| SymbolicEngine ARM register state | Done (2026-11-22), ADR-034 | [Checkpoint](symbolic-register-unit/README.md): 217/217 exact cases, 12/12 bridge gate, four shadow modes, binding-free ARM32/AArch64 consumer | Retained |
| SymbolicEngine byte memory and aligned cache | Done (2026-11-22), ADR-036 | 444/444 exact cases, 12/12 bridge gate, four shadow modes and binding-free tests on both ARM targets. [Checkpoint](symbolic-memory-unit/README.md) | Retained |
| Fixed-address SymbolicEngine array memory native planning | Historical checkpoint complete (2026-11-22), ADR-037 | [Plan](symbolic-array-memory-plan.md), [validation](symbolic-array-memory-planning/validation.json): 158 scenarios ten times each, 2,932 operations/run, 1,212 independent assertions, nine exact errors, 30,221 retained native cases exact and 834 prior artifacts preserved | Approved and implemented under ADR-038; historical evidence unchanged |
| Fixed-address SymbolicEngine array memory implementation | Done (2026-11-22), ADR-038 | [Checkpoint](symbolic-array-memory-integration/README.md), [validation](symbolic-array-memory-integration/validation.json): 377/377 new cases, all 20 retained adapters rebuilt and 30,221/30,221 exact, seventeen gates 12/12, four shadow modes, 549 workspace tests, pure memory consumer and over 20,000-level histories on 256 KiB; bridge benchmark 1.31x | Stop at this implementation checkpoint |
| ARM memory LEA and symbolic array reads | Done (2026-11-22), ADR-039; claim `codex-symbolic-address-2026-11-22` completed | [Checkpoint](symbolic-address-integration/README.md), [validation](symbolic-address-integration/validation.json): 219/219 new exact cases, 20 retained adapters rebuilt with 30,221/30,221 exact cases, eighteen gates 12/12, four shadow modes with zero mismatches, 551 workspace tests, typed ARM32/AArch64 LEA/array tests; bridge benchmark 2.26x | Stop at this implementation checkpoint |
| Symbolic memory expression removal | Native planning complete (2026-11-22), ADR-040. Claim `codex-symbolic-memory-removal-plan-2026-11-22` completed | [Plan](symbolic-memory-removal-plan.md), [validation](symbolic-memory-removal-planning/validation.json). 24 native scenarios ten times each, 80 observation rows per pass, 30,817 retained cases exact | Implemented under ADR-041 |
| Symbolic memory expression removal implementation | Done (2026-11-22), ADR-041. Claim `codex-symbolic-memory-removal-2026-11-22` completed | [Checkpoint](symbolic-memory-removal-unit/README.md), [validation](symbolic-memory-removal-unit/validation.json). 246/246 exact new cases, 30,817/30,817 retained, fifteen gates 12/12, four shadow modes, 553 workspace tests and 2.60× on the 24 native fixtures through the adapters | Stop at this implementation checkpoint |
| Symbolic register expression removal native planning | Complete (2026-11-22), ADR-042; claim `codex-symbolic-register-removal-plan-2026-11-22` | [Plan](symbolic-register-removal-plan.md), [validation](symbolic-register-removal-planning/validation.json): 13 ARM32/AArch64 scenarios, ten identical runs each, 36 observation rows and eight invalid requests | Historical planning evidence retained |
| Symbolic register expression removal implementation | Done (2026-11-22), ADR-043; claim `codex-symbolic-register-removal-2026-11-22` | [Checkpoint](symbolic-register-removal-unit/README.md), [validation](symbolic-register-removal-unit/validation.json): 224/224 new cases, 31,063 retained exact cases, sixteen gates, four shadow modes, 555 workspace tests; bridge bench 6.14x | Stop at this implementation checkpoint |
| Engine copy and assignment native planning | Historical checkpoint complete (2026-11-22), ADR-044 | [Plan](symbolic-engine-copy-plan.md), [validation](symbolic-engine-copy-planning/validation.json): 31 scenarios ten times each, 251 observation rows and 973 independent assertions | Approved and implemented under ADR-045; frozen evidence preserved |
| Engine copy and assignment implementation | Done (2026-11-22), ADR-045; claim `codex-symbolic-engine-copy-2026-11-22` | [Checkpoint](symbolic-engine-copy-unit/README.md), [validation](symbolic-engine-copy-unit/validation.json): 254/254 new cases, 31,287 retained native/Rust cases exact, 25 gates 12/12, four shadow modes, 575 workspace tests, eight typed tests and 256 KiB deep histories; bridge bench 2.00x | Stop at this implementation checkpoint |
| Memory-area native overloads and explicit concretization array flag | Historical native planning complete (2026-11-22), ADR-046 | [Plan](symbolic-memory-area-plan.md), [validation](symbolic-memory-area-planning/validation.json): 250 scenarios ten times each, 11,810 assertions/pass, 31,541 retained exact native/Rust cases | Approved and implemented under ADR-047; frozen evidence preserved |
| Memory-area API implementation | Done (2026-11-22), ADR-047; claim `codex-symbolic-memory-area-2026-11-22` | [Checkpoint](symbolic-memory-area-unit/README.md), [validation](symbolic-memory-area-unit/validation.json): 493/493 new cases, 31,541 retained native/Rust cases exact, nineteen gates 12/12 and four shadow modes | Binding-free area/range/array-flag methods on both ARM CPUs; stop at this checkpoint |
| Direct ARM32/AArch64 TaintEngine | Implemented (2026-11-22), ADR-049 | [Implementation](taint-engine-unit/README.md) and [validation](taint-engine-unit/validation.json) | Parent registers, memory bytes, pointer mode and expression flags |
| TaintEngine copy and dependency assignment planning | Historical native checkpoint (2026-11-22), ADR-050 | [Plan](taint-engine-copy-plan.md), [validation](taint-engine-copy-planning/validation.json): 180 scenarios ten times each, 13,564 assertions/pass, 32,708 retained exact native/Rust cases | Approved and implemented under ADR-051; frozen evidence preserved |
| TaintEngine copy and dependency assignment implementation | Implemented (2026-11-22), ADR-051; claim `codex-taint-engine-copy-2026-11-22` | [Implementation](taint-engine-copy-unit/README.md), [validation](taint-engine-copy-unit/validation.json): 416/416 exact cases, 32,708 retained native/Rust cases, 21 gates 12/12, four shadow modes and 597 workspace tests; bridge bench 3.93x | Explicit source registry; source CPU for construction, receiving CPU for assignment; stop at this checkpoint |
| Context ownership and direct concrete callbacks | Implemented (2026-11-22), ADR-053, claim `codex-context-callback-2026-11-22` | [Plan](context-callback-plan.md), [implementation](context-callback-unit/README.md), [validation](context-callback-unit/validation.json) | 453/453 exact cases, 12 gate checks and four shadow modes. All 28 retained adapters pass 33,124 native and Rust replay cases. |
| Context LEA and memory-read callback refresh | Implemented (2026-11-23), ADR-055, claim `codex-context-lea-2026-11-23` | [Plan](context-lea-plan.md), [implementation](context-lea-unit/README.md), [validation](context-lea-unit/validation.json) | 471/471 exact cases, 260 frozen inputs, four shadow modes and thirty gates 12/12; all 33,577 retained native/Rust cases pass. Stop at this checkpoint. |
| Decorated register / immediate AST construction | Done (2026-11-23), ADR-057; claim `codex-operand-ast-2026-11-23` completed | [Plan](operand-ast-plan.md), [implementation](operand-ast-unit/CHECKPOINT.md), [validation](operand-ast-unit/validation.json): 4,917 exact cases, four shadow modes, all 31 gates 12/12, 34,048 retained native/Rust cases, 614 workspace tests | Retained; instruction-aware integration completed under ADR-059. |
| Instruction-aware ARM operand AST read planning | Native planning complete (2026-11-23), ADR-058; claim `codex-instruction-read-plan-2026-11-23` | [Plan](instruction-read-plan.md), [validation](instruction-read-planning/validation.json): 1,124 native scenarios ten times each; 1,303 frozen inputs, 6,263 independent semantic rows/pass | Approved and implemented under ADR-059; frozen evidence preserved. |
| Instruction-aware ARM operand AST read implementation | Done (2026-11-23), ADR-059; claim `codex-instruction-read-2026-11-23` completed | [Implementation](instruction-read-unit/CHECKPOINT.md), [validation](instruction-read-unit/validation.json): 1,514 exact cases, four shadow modes, all 32 gates 12/12, 38,965 retained native/Rust cases and 623 tests; fixture benchmark 2.65x | Stop at this implementation checkpoint. |
| Instruction-associated register/volatile expression planning | Native planning complete (2026-11-23), ADR-060; claim `codex-instruction-expression-plan-2026-11-23` | [Plan](instruction-expression-plan.md), [validation](instruction-expression-planning/validation.json): 784 scenarios ten times, 1,010 frozen inputs, 23,653 independent assertions/pass; all 40,479 retained native/Rust cases exact | Approved and implemented under ADR-061; both observers and all frozen evidence remain preserved. |
| Instruction-associated register/volatile expression implementation | Done (2026-11-23), ADR-061; claim `codex-instruction-expression-2026-11-23` completed | [Implementation](instruction-expression-unit/CHECKPOINT.md), [validation](instruction-expression-unit/validation.json): 1,221 exact new cases, four shadow modes, all 33 gates 12/12, 40,479 retained native/Rust cases and 635 tests; fixture benchmark 8.21x | Stop at this implementation checkpoint. |
| Instruction / OperandWrapper native contract and coverage plan | Native planning complete (2026-11-21), ADR-028; claim `codex-instruction-plan-2026-11-21` completed | [Proposal](instruction-plan.md), [validation](instruction-planning/validation.json): 1,003 scenarios ten times each, 22,568 operations/run, 55 kinds/three printers, all 512 widths, two reachable Instruction errors, nine original methods twice, 9,792 prior cases retained | Historical native evidence; user approved implementation and its boundaries under ADR-029 |
| Instruction / OperandWrapper implementation | Done (2026-11-22), ADR-029; claim `codex-instruction-2026-11-21` completed | [Checkpoint](instruction-integration/README.md), [validation](instruction-integration/validation.json): 1,245 new exact cases, nine gates 12/12, 13,201 retained exact cases, 45 shadow mode runs with zero mismatches, 414 workspace tests plus four pure-consumer tests, six 20,000-deep releases on 256 KiB; bridge benchmark 1.04x | Stop at this implementation checkpoint |
| Instruction-associated memory creation and OperandWrapper dispatch planning | Native planning complete (2026-11-23), ADR-062; claim `codex-instruction-memory-write-plan-2026-11-23` | [Plan](instruction-memory-write-plan.md), [validation](instruction-memory-write-planning/validation.json): 1,276 scenarios ten times, 1,430 frozen inputs, 126,198 independent assertions/pass; unchanged production, all 41,700 retained native/Rust cases and 635 workspace tests pass | Approved and implemented under ADR-063; frozen planning evidence preserved. |
| Instruction-associated memory creation and OperandWrapper dispatch implementation | Done (2026-11-23), ADR-063; claim `codex-instruction-memory-write-2026-11-23` completed | [Implementation](instruction-memory-write-unit/CHECKPOINT.md), [validation](instruction-memory-write-unit/validation.json): 1,641 exact cases, four shadow modes, all 34 gates 12/12, 41,700 retained native/Rust cases and 647 tests; fixture benchmark 2.27x | Stop at this implementation checkpoint. |
| Direct solver-free AST simplification and symbolic dispatch planning | Native planning complete (2026-11-23), ADR-064; claim `codex-symbolic-simplification-plan-2026-11-23` | [Plan](symbolic-simplification-plan.md), [validation](symbolic-simplification-planning/validation.json): 400 scenarios ten times, 554 frozen inputs; 43,341 retained native/Rust cases and 647 workspace tests pass | Approved and implemented under ADR-065; frozen evidence preserved. |
| Direct solver-free AST simplification and symbolic dispatch implementation | Done (2026-11-23), ADR-065; claim `codex-symbolic-simplification-2026-11-23` completed | [Implementation](symbolic-simplification-unit/CHECKPOINT.md), [validation](symbolic-simplification-unit/validation.json): 765 exact cases, four shadow modes, all 35 gates 12/12, 43,341 retained native/Rust cases and 660 tests; fixture benchmark 3.01x | Stop at this implementation checkpoint; automatic allocation integration remains separate. |
| Automatic symbolic-expression allocation and volatile attachment planning | Native planning complete (2026-11-23), ADR-066; claim `codex-symbolic-allocation-plan-2026-11-23` | [Plan](symbolic-allocation-plan.md), [validation](symbolic-allocation-planning/validation.json): 72 scenarios ten times, 114 frozen transport cases, 720 native calls, 42 invalid requests | Approved and implemented under ADR-067; frozen planning evidence preserved; implicit allocation hooks remain separate |
| Automatic symbolic-expression allocation and volatile attachment implementation | Done (2026-11-23), ADR-067; claim `codex-symbolic-allocation-2026-11-23` | [Implementation](symbolic-allocation-unit/IMPLEMENTATION_STATUS.md), [validation](symbolic-allocation-integration/validation.json): 325/325 cases, gate 12/12, four clean shadow modes, 44,106 retained cases, 666 workspace tests; bridge benchmark 81.25x | Stop at this checkpoint; implicit allocation hooks remain separate |
| Callback-aware instruction register allocation planning | Done (2026-11-23), ADR-068; claim `codex-register-allocation-plan-2026-11-23` completed | [Plan](register-allocation-plan.md), [validation](register-allocation-planning/validation.json): 1,080 native scenarios, 1,150 frozen inputs | Approved and implemented under ADR-069; frozen evidence preserved |
| Callback-aware instruction register allocation implementation | Done (2026-11-23), ADR-069; claim `codex-register-allocation-2026-11-23` completed | [Checkpoint](register-allocation-unit/CHECKPOINT.md), [validation](register-allocation-integration/validation.json): 1,361 exact cases, gate 12/12, four shadow modes and 676 workspace tests; fixture bench 9.07x | Retained |
| Callback-aware register symbolization planning | Done (2026-11-23), ADR-070; claim `codex-register-symbolization-plan-2026-11-23` completed | [Plan](register-symbolization-plan.md), [validation](register-symbolization-planning/validation.json): 1,368 scenarios, 1,448 frozen inputs and 74,992 independent assertions/pass | Approved and implemented under ADR-071; frozen evidence preserved |
| Callback-aware register symbolization implementation | Done (2026-11-23), ADR-071; claim `codex-register-symbolization-2026-11-23` completed | [Checkpoint](register-symbolization-unit/CHECKPOINT.md), [validation](register-symbolization-integration/validation.json): 1,659 exact cases, gate 12/12, four shadow modes, 45,792 retained cases and 690 workspace tests; fixture bench 6.53x | Stop at this implementation checkpoint |
| Callback-aware direct memory symbolization planning | Done (2026-11-24), ADR-072; claim `codex-memory-symbolization-plan-2026-11-24` completed | [Plan](memory-symbolization-plan.md), [validation](memory-symbolization-planning/validation.json): 3,520 scenarios, 3,608 frozen inputs, 179,472 independent assertions/pass; 256 supplementary native scenarios; all 47,451 retained cases pass | Approved and implemented under ADR-073; frozen evidence preserved |
| Callback-aware direct memory symbolization implementation | Done (2026-11-24), ADR-073; claim `codex-memory-symbolization-2026-11-24` completed | [Checkpoint](memory-symbolization-unit/CHECKPOINT.md), [validation](memory-symbolization-integration/validation.json): 3,819 exact cases, gate 12/12, four shadow modes, 47,451 retained cases and 703 workspace tests; fixture bench 1.89x | Stop at this implementation checkpoint |
| Callback-aware memory-area symbolization implementation | Done (2026-11-24), ADR-075; claim `codex-memory-area-symbolization-2026-11-24` completed | [Checkpoint](memory-area-symbolization-unit/CHECKPOINT.md), [validation](memory-area-symbolization-integration/validation.json): 2,940 exact cases, gate 12/12, four shadow modes and 712 workspace tests at that checkpoint | Retained; original evidence unchanged |
| Callback-aware instruction memory allocation planning | Done (2026-11-24), ADR-076; claim `codex-memory-allocation-plan-2026-11-24` completed | [Plan](memory-allocation-plan.md), [validation](memory-allocation-planning/validation.json): 5,120 native scenarios, 5,232 frozen inputs and 129,168 explicit assertions per pass | Approved and implemented under ADR-077; frozen evidence unchanged |
| Callback-aware instruction memory allocation implementation | Done (2026-11-24), ADR-077; claim `codex-memory-allocation-2026-11-24` completed | [Checkpoint](memory-allocation-unit/CHECKPOINT.md), [validation](memory-allocation-integration/validation.json): 5,443 exact cases, gate 12/12, four shadow modes, 54,210 retained cases, 722 tests and 16 focused lifetime scenarios | Stop at this checkpoint; automatic concretization remains separate |
| Callback-aware memory concretization planning and implementation | Done (2026-11-24), ADR-078/079; claim `codex-memory-concretization-2026-11-24` completed | [Checkpoint](memory-concretization-unit/CHECKPOINT.md), [validation](memory-concretization-integration/validation.json): 7,461 exact cases, gate 12/12, four shadow modes, 59,653 retained cases, 732 tests and 48 focused lifetime scenarios | Historical evidence preserved |
| Context register and all-state concretization controls planning | Done (2026-11-24), ADR-080; claim `codex-concretization-controls-plan-2026-11-24` completed | [Plan](concretization-controls-plan.md), [validation](concretization-controls-planning/validation.json): 2,163 scenarios, 2,237 frozen inputs, 25,203 complete model rows/pass; all 67,114 retained cases pass | Implemented under ADR-081; frozen planning preserved |
| Context register and all-state concretization controls implementation | Done (2026-11-24), ADR-081; claim `codex-concretization-controls-2026-11-24` completed | [Checkpoint](concretization-controls-unit/CHECKPOINT.md), [validation](concretization-controls-integration/validation.json): 2,448 exact cases, gate 12/12, four clean shadows, 67,114 retained cases and 740 tests; fixture bench 2.86x | Stop at this implementation checkpoint; frozen planning retained |
| ARM instruction semantics / IR integration | Delivered under ADR-138/143, plus accepted R01 MOV correction | [IR checkpoint](ir-builder-unit/CHECKPOINT.md), [ARM form checkpoint](arm-instruction-forms-unit/CHECKPOINT.md), [MOV correction](aarch64-mov-lanes-unit/CHECKPOINT.md): 175 AArch64 and 92 ARM32 routes; finite forms/callers | Retain explicit ISA, callback, graph and safe-ownership boundaries |
| Unified standalone Rust library | Delivered under ADR-146 | [Rust facade](ferriton/README.md), [SDK contract](migration-audit-r11-r13/CONTRACTS.md), [isolated installation](migration-audit-r11-r13/sdk-installation.json) | Rebuild and verify SDK after source changes; original Python/C++ interfaces and publishing remain excluded |

Symbolic/taint/AST/path behavior needed by ARM execution is in scope under ADR-005.
Solver queries, public backend AST converters, Synthesis and LLVM services are
delivered under their later checkpoints and default-off backend features.
The [maintained contract](migration-audit-r14-r15/contracts.md) records these
capabilities and their evidence. Finite corpus tests do not prove every input.

The historical ADR-089 measured map contains 47 adapters and 83,945 recorded cases.
[Historical measured adapter map](callback-clear-integration/PORT_MAP.md);
the root `PORT_MAP.md` retains historical absolute paths.

## Historical next continuation (ADR-089; superseded)

The following instructions describe the pause at ADR-089. They do not identify
current blockers or require repeating approvals for work completed since then.
Use the current audit and maintained module contracts for continuation.

ADR-089 completes the approved scoped-clear unit. Preserve
[the checkpoint](callback-clear-unit/CHECKPOINT.md), frozen ADR-088 planning,
all recordings/generated files and the initial dirty boundary. Stop here;
select and approve a new concrete bounded plan on continuation. Context
lifecycle, CPU-state replacement, BasicBlock simplification, segment
arithmetic, ARM execution/IR, solver and LLVM remain separate. Load
rust-anything next. No original source binding is activated.

The following notes describe preceding checkpoints.

ADR-072 is the current native planning checkpoint. Review
[memory-symbolization-plan.md](memory-symbolization-plan.md) before implementing
the direct single-access Context/scoped API. Preserve pre-GET address/size
snapshots, the one captured raw SET, aligned/array staging, descending byte
installation, nested IDs, weak lifetimes and failure timing. Keep prior
recordings, generated bindings, production dependencies and dirty work intact.
Await approval of this concrete unit before bridge generation or production
edits. Load rust-anything on continuation.

The following notes describe preceding checkpoints.

ADR-071 completes callback-aware register symbolization. Preserve both raw
writes, early weak variable publication, later expression reservation,
preservation-read selection of the current owner, insertion-root lifetime
through assignment, consumed IDs, nested state and exact dead-AST-value errors.
The approved frozen plan and 1,659 recorded cases remain unchanged. Stop at
this implementation checkpoint. Memory symbolization and other implicit
allocation paths need their own concrete plans and approval. No source
activation or next unit was performed. Load rust-anything on continuation.

The following notes describe preceding checkpoints.

ADR-070 is the current native planning checkpoint. Review
[register-symbolization-plan.md](register-symbolization-plan.md) before
implementing callback-aware register symbolization. Preserve the two raw
writes, immediately published variable, later expression reservation,
preservation-read timing, insertion-root lifetime through assignment and
independent weak AST/value ownership. Keep the explicit callback-free seeding
APIs unchanged. Await approval of this concrete unit before bridge generation
or production edits. Load rust-anything on continuation.

The following notes describe preceding checkpoints.

ADR-069 completes callback-aware instruction register allocation and the
existing OperandWrapper register route. Preserve the frozen plan, 1,361 new
cases, staged reserve/publish order, insertion temporary lifetime, callback
mutation/failure behavior, captured writes and duplicate live-ID attachment.
Stop at this implementation checkpoint. Register symbolization and other
implicit allocation paths need separate concrete plans and approval. No source
activation or next unit was performed. Load rust-anything on continuation.

The following notes describe preceding checkpoints.

ADR-068 is the current planning checkpoint. Review
[register-allocation-plan.md](register-allocation-plan.md) before implementing
the instruction register allocation slice. Reuse ADR-067's staged allocator,
preserve early ID capture, callback-safe assignment and live-ID attachment,
then record/build/diff/bench/shadow/gate this one unit. No new bridge or source
activation has occurred. Preserve all prior evidence and dirty work. Load
rust-anything on continuation.

The following notes describe the preceding completed implementation checkpoints.

ADR-067 completes the callback-safe symbolic allocation checkpoint. The
approved slice covers generic Context volatile creation and
instruction-associated volatile creation; implicit register, memory, array,
aligned and concretization allocation remain separate. Preserve native
reserve-before-callback, publish-after-success, nested ID and duplicate
attachment behavior. Stop here; the next unit requires its own plan and
approval.

ADR-065 completes the approved direct simplification and symbolic callback
dispatch unit. Stop at this implementation checkpoint. Preserve all frozen
witnesses, implementation boundaries and existing dirty work. The next bounded
unit needs its own concrete plan and go-ahead. Existing expression allocation
remains callback-free; automatic allocation hooks and ID reservation need a
separate unit. Arbitrary graph edits beyond returned replacements,
callback-list/lifecycle mutation during dispatch, BasicBlock simplification,
segment arithmetic, ARM execution/IR and solver/LLVM remain separate. No source
activation or next unit was performed. Reproduction and evidence are linked
in the [handoff](HANDOFF.md). Load rust-anything before continuing.
