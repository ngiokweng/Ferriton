# Complete LLVM conversion and simplification module

Status: complete, 2026-11-27, under ADR-142. Claim
`codex-llvm-2026-11-27` is closed. The user approved this complete module
and its internal waves under ADR-137. [Checkpoint](llvm-unit/CHECKPOINT.md),
[implementation/build contracts](research/llvm-implementation.md) and
[validation](llvm-integration/validation.json) contain the final evidence.

Delivered: both converters and persistent state, direct module/value APIs,
native O3, stream/expression exports, nullable reverse results and all related
owner/scoped ARM Context callers. The default-off backend uses Inkwell 0.11.0
and LLVM 20.1.8. Rust links dynamic LLVM-C; the separate enabled original
reference uses MT static libraries. This resolves the SDK CRT mismatch found
in build preflight. Historical SDK/build assumptions below record the approved
plan; the implementation document records the actual dependency choice.

1,481 exact new cases, 282 direct native/Rust API scenarios, three original
LLVM tests (50 captured calls), three ARM producer/consumer programs,
14/14 gate, four clean shadow modes and eight affected gates pass. All eight
LLVM/Z3/Bitwuzla combinations pass. Workspace fmt/check/Clippy, 1,363 tests
and Debug/Release builds pass. The complete native/Rust replay matches
346,766 cases across 87 adapters, including all 345,285 retained cases.
The original 958-case prefix, 10,306-file preservation baseline and old
dependency versions/checksums remain intact.

The full corpus bridge benchmark is 404.044 microseconds native versus
179.918 microseconds Rust per call (2.246x). Warmed successful raw/O3/reverse
subsets are 5.425x/3.287x/2.992x respectively; their weighting differs from
the full corpus and does not establish application performance. LLVM remains
a native dependency; validation is Windows x64 MSVC. No next module is claimed.

## Scope and first unit

Port the complete pinned Triton LLVM module: `TritonToLLVM`, `LLVMToTriton`,
`LiftingToLLVM`, feature-gated lifting-engine composition and all related
owner/scoped ARM Context callers. Include AST and symbolic-expression export,
optimized/unoptimized IR, direct reverse conversion, LLVM simplification,
shared graph/variable ownership, persistent converter state, errors and
lifecycle integration. Reuse the existing AST, symbolic registry and Solver.
The source pin is `0ff0315021c416995e169334b25eb84f818caaeb` in
`rust/oracle-native/triton-pinned`; its worktree is clean.

Propose an optional `llvm` feature, disabled by default, using one pinned
LLVM 20.1.8 Windows x64 MSVC SDK for both the original reference and Rust.
Use Inkwell 0.11.0 with its LLVM-20.1 binding, subject to the build preflight
below. Keep native LLVM as the optimizer; production conversion/orchestration
is Rust, without Python or original Triton fallback. This is a native LLVM
dependency, not a rewrite of LLVM itself. Existing SMT features remain
independently selectable. Preserve Windows-only validation and existing ISA,
foreign-owner/lifecycle and release-target boundaries.

Python/C++ characterization helpers and original tests stay in their source
languages. Architecture-independent AST fixtures from x86 tests can be reused
on ARM without adding x86 machine-code execution. JIT/executing arbitrary
LLVM IR, general control-flow reconstruction and new reverse opcodes beyond
the original are outside this source module's contract.

## Source and contract inventory

[Inventory](llvm-planning/source-inventory.json) fingerprints 25 native/Rust
inputs and enumerates 46 forward node kinds, 21 reverse instruction opcodes,
ten comparison predicates and three recognized intrinsic families. Source
paths in this table are relative to the pinned `src/libtriton/`, except
`src/testers/` paths, which are relative to the pinned repository root.

| Source | Contracts delivered together |
| --- | --- |
| `ast/llvm/tritonToLLVM.cpp:28`, `:37`, `includes/triton/tritonToLLVM.hpp` | Converter/module ownership; persistent `llvmVars`; collect/unroll variables, sort by symbolic ID, exact names and parameter order; only 8/16/32/64/128-bit symbolic arguments; arbitrary legal result widths; named functions and repeated conversions into one module. |
| `tritonToLLVM.cpp:94`, `:134` | Reversed child extraction, shared/reference lookup, constant folding, all 46 dispatched kinds, exact arithmetic/comparisons/logical conversions, rotations, concatenation/extraction/extensions, memory load/store and byte-swap; all explicit errors and reachable map failures. Preserve original behavior rather than promise every legal AST kind is liftable. |
| `tritonToLLVM.cpp:113-127` | Exact target-independent `PassBuilder` default per-module O3 pipeline and analysis/proxy registration. The source comment mentions Oz but the implementation runs O3 only. LLVM version and pipeline are part of observable IR/AST behavior. |
| `ast/llvm/llvmToTriton.cpp:15`, `:20`, `:25`, `includes/triton/llvmToTriton.hpp` | Both constructors: full Context allocates variables, AST-only converter resolves existing variable nodes. All 21 supported opcodes, ten integer predicates, constants/arguments, bswap/ctpop/fshl intrinsics, unknown-call/load/PHI symbolization and unsupported-instruction errors. Preserve logical-versus-bitvector reconstruction and exact graph shape. |
| `llvmToTriton.cpp:261`, `:279`, `:297` | Persistent name-keyed variable cache, allocation order/aliases/widths, module/function lookup, entry-block terminator conversion and direct-value conversion. This is not whole-function control-flow reconstruction. Native-only probes exercise the direct APIs not exposed by Python. |
| `engines/lifters/liftingToLLVM.cpp:26-64`, `includes/triton/liftingToLLVM.hpp`, `includes/triton/liftingEngine.hpp:54-65` | Both streaming export overloads and stream identity/appending, fresh LLVM context per call, exact module dump, expression reference closure, default name/optimization flag; simplify via optimized `__tmp` module and AST-only reverse conversion into the original graph context. |
| `context/context.cpp:893-905`, `:1375-1385`, `:1413-1419`, `includes/triton/context.hpp` | Preserve Solver > LLVM > symbolic-callback simplify selection, lifting-engine guard before feature availability, disabled-LLVM errors, AST/expression overloads, engine removal/reset/architecture changes and owner/scoped Context forwarding. Keep existing simplify APIs source-compatible. |
| `bindings/python/objects/pyTritonContext.cpp:2322-2374`, `:3138-3194` | Characterization argument validation, exception text and conversion of stream/AST outputs. This seam alone cannot validate native converter reuse, direct reverse APIs or stream ownership. |
| `src/testers/unittests/test_ast_simplification.py:729-742`, `test_ast_representation.py:278-280`, `test_smt_array.py:127-131` | Original XOR simplification, broad representation/lifting and memory-array examples; capture calls where runnable and add ARM32/Thumb/AArch64 producer-conversion-consumer workloads. These tests are feature-gated and can silently skip without an enabled reference. |

## Analysis and dependency readiness

The [repository analysis](llvm-planning/analyze-repository-summary.json)
detects Python verification infrastructure: 281 units, 110 ready, 152 caution,
19 blocked, zero keep. Its `start_here` list begins with existing error-tracing,
CPU and value-verification fixtures. The blocked units use dynamic code;
reported `unknown` imports are predominantly local adapters/helpers plus
verification dependencies such as Triton/Keystone. They are not proposed
production Rust dependencies. No `fit=none` dependency was reported.

The explicit [native C analysis](llvm-planning/analyze-native-c.json) reports
six wave-zero units: unrelated MD5 is `start_here`, five header/fixture units
are `keep`, none are blocked, and four parse errors occur. The tool does not
analyze the requested C++ implementation. Those recommendations therefore
cannot determine LLVM's delivery order. The source inventory above governs
this complete module. Neither Ferriton nor the pinned source has a CodeGraph
index; no index was created.

The existing Rust code has Python/SMT export and solver/callback simplification,
but no LLVM implementation or LLVM dependency in Cargo.lock. Both retained
reference builds disable LLVM. An [18-case native planning witness](llvm-planning/native-disabled-smoke.json),
run twice, confirms ARM32/AArch64 feature errors, unconfigured lifting-engine
precedence, the callback path and Solver winning when both flags are true.
This is not enabled-LLVM coverage, a Rust differential or a gate result.

[Dependency research](research/llvm-contracts.md) and
[candidate metadata](llvm-planning/dependency-candidates.json) identify a
published Windows LLVM SDK and maintained Rust bindings. Inkwell is a
**partial fit**: its safe O3 runner requires a target machine, while native
Triton supplies none. A tiny isolated, documented `LLVMRunPasses` boundary
may be necessary to preserve target-independent optimization; do not invent
a target machine or silently replace the optimizer. No missing crate is
being reimplemented.

The LLVM-enabled native reference and Rust link check remain prerequisites.
No usable full LLVM SDK was discovered in the current command environment;
libclang used by Solver is not that SDK. The proposed official archive is
939,541,912 bytes compressed. After approval, download and verify it into an
isolated task directory, check headers/libraries/llvm-config and MSVC runtime
compatibility, and build a separate LLVM-enabled oracle without changing
the historical disabled oracle or successful verification receipts. A
publishable dependency fit is contingent on that build; do not characterize
enabled LLVM using feature-disabled errors or mark the module complete if
the prerequisite fails.

## Internal order within one module

| Wave | Work | Required evidence |
| --- | --- | --- |
| 0: reference and bridge | Preserve retained evidence; obtain the pinned SDK; compile/link the original with LLVM and an isolated Rust binding probe. Extend one module-level observation adapter with native-only converter/value/stream probes. Analyze/bridge it and record domain inputs plus original test calls before production edits. | SDK/source/oracle hashes, actual enabled feature flags, repeatable original IR/AST/state/errors, version-matched Rust linking and a characterization corpus. |
| 1: complete conversions | Implement both converters, persistent state, native O3, export and simplify, reusing the existing graph/value types. Keep the verification adapter in generated `src/port.rs`; refresh bindings after signature changes. | Focused exact differential checks, source-derived Rust tests and direct native/Rust API probes covering every inventory row. |
| 2: integrate callers | Add the optional feature and owner/scoped Context methods, lifecycle guards and existing simplify selection; exercise real ARM programs and original consumers. | Binding-free ARM32/Thumb/AArch64 integration and affected graph/registry/Context/Solver/export tests, without changing old APIs or recordings. |
| 3: module milestone | Finish the checklist and run the full delivery validation. Update MAP/HANDOFF/decision/checkpoint with measured results. | Exact new/retained diffs, build/bench/shadow/gate, all affected retained gates, feature matrix, workspace checks/tests and Debug/Release builds. |

Prefer a binding-free `llvm-core` only if needed for direct public converters,
LLVM lifetimes and dependency ownership; keep the AST core independent of ARM
Context. Reverse variable allocation can accept the existing registry/service
boundary rather than introduce an AST-to-Context dependency cycle. Use one
module adapter, not separate approval/crate/checkpoint sequences per function.

## Acceptance checklist and compatibility risks

- [x] Forward conversion covers every dispatched node kind, both optimization
  settings, constants through 512 bits, allowed/disallowed argument widths,
  symbolic ID/name ordering, shared DAGs/references, repeated converter use,
  duplicate function names, stream append/identity and exact IR bytes.
- [x] Reverse probes cover both constructors, module/direct-value overloads,
  all supported opcodes/predicates/intrinsics, names/aliases, absent variables,
  reused converter caches, variable allocation/weak-registry state, errors
  and partial state. Preserve native wide `getLimitedValue()` saturation;
  do not silently repair it into an arbitrary-precision conversion.
- [x] Exercise logical/bitvector i1 conversions, signed modulo expansion,
  byte-swap limits, rotations, oversized shifts, divide-by-zero/signed overflow,
  poison/undef and unsupported LLVM values. The original rotate/fshl lowering
  has behavior distinct from a corrected mathematical rotation. Probe
  assertion/crash-prone cases in isolated subprocesses. Constant storage for
  non-64-aligned widths above 64 includes uninitialized native limbs: identify
  its defined/undefined boundary before claiming deterministic compatibility.
- [x] Characterize array/select/store lowering and reverse LOAD symbolization
  rather than assume memory round-trips. Preserve unsupported-kind errors;
  do not add a general memory model or execute emitted memory accesses.
- [x] Simplification preserves graph context, existing variable owners/values,
  references, IDs, modes and output AST/text/hash/width/type; compare exact
  source behavior, not just evaluations. LLVM may introduce an unsupported
  instruction/intrinsic; preserve the original resulting error.
- [x] Original simplification and representation/array tests actually execute
  with LLVM enabled. ARM32, Thumb and AArch64 programs produce symbolic ASTs,
  lift and simplify them, reevaluate with changed inputs and consume results
  through existing assignment/execution APIs.
- [x] Lifecycle and scoped callers cover unconfigured/removed/reinitialized
  engines, architecture changes, retained owners and callback entry points
  within accepted ownership/reentry boundaries. When both flags are true,
  Solver takes precedence even if LLVM is unavailable.
- [x] All eight combinations of LLVM/Z3/Bitwuzla features compile and follow
  their native capability guards; include enabled-LLVM with no SMT backend.
  Keep new dependencies optional and old dependency versions/checksums intact.
- [x] No normalized IR, widened tolerance, edited recording, known-difference
  exception, relaxed gate or original fallback is introduced. Any newly
  required behavior change is a separate user decision, not a routine fix.

## Test impact and completion

Focused tests cover the LLVM converters and caller integration, existing
AST/reference/mutation tests, symbolic variable/registry ownership, symbolic
export and solver/callback simplification. Shared AST or lifecycle changes
expand impact to both CPU architectures immediately. At the single module
milestone, run new and affected retained `build`, `diff`, `bench`, `shadow`
and `gate`; all retained native/Rust corpora; the feature matrix above; and
the workspace fmt/check/Clippy/test/Debug/Release commands in
[delivery-plan.md](delivery-plan.md). Preserve audited retained verifiers.

Benchmark the original and Rust with matching LLVM versions, optimization
flags and bridge costs, separating raw export, O3 and reverse conversion as
useful supporting measurements. Report any slower path; do not assume Rust
improves native LLVM work. The completed results are recorded at the top
of this plan and in the checkpoint. All in-scope checklist items and required checks pass; stop at
this complete-module checkpoint before another module.
