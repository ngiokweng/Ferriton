# Complete Solver module migration proposal

Status: complete under ADR-140, 2026-11-27. The user approved this plan and
the complete Solver module after its presentation. This document supplies the
module plan and first unit required by rust-anything step 1. One approval covers the entire module below;
its internal steps do not create per-API approvals or deliveries (ADR-137).

The entire inventory below is delivered, including both backends and Context
callers. [Checkpoint](solver-unit/CHECKPOINT.md) and
[validation](solver-integration/validation.json) retain final measured evidence:
6,026 exact new cases, 338,191 retained cases, 14/14 Solver gate checks,
six affected gates, four feature configurations and 1,347 workspace tests.
The overall bridge benchmark is effectively similar; the warmed Z3 simplify
sample is 1.84x slower and remains an explicit delivery limitation.
The baseline/dependency findings below describe the planning-time state;
their Windows build-fit questions are resolved in the checkpoint/build guide.

## Proposed scope and first unit

The first and only delivery unit is the complete Triton Solver integration:
engine selection and ownership, models and statuses, the custom-solver
interface, Z3 and optional Bitwuzla backends, their required AST conversion,
and ARM Context callers/lifecycle. Z3 is the default when enabled, matching
the original. Bitwuzla stays an optional build feature, but its implementation
and validation are part of this proposal. A Z3-only result would be an
incomplete delivery of this proposed scope unless the user changes it.

Port Triton's integration layer to safe Rust while retaining the upstream
native SMT libraries through maintained Rust bindings. Rewriting Z3 or
Bitwuzla's solving algorithms is outside this module. LLVM, x86 execution,
new release targets and source-language activation retain existing boundaries.

The source pin is `rust/oracle-native/triton-pinned`, commit
`0ff0315021c416995e169334b25eb84f818caaeb`. Native paths below are relative to
that pin. Reuse the existing shared graph, variables, numeric types and ARM
execution; do not introduce an alternate solver AST as production state.

## Complete contract inventory

| Source | Contract moving together |
| --- | --- |
| `engines/solver/solverEngine.cpp:18-130`, `includes/triton/solverEngine.hpp` | Construction and feature-dependent defaults; get/set solver and instance; owned custom solver; validity/name; model(s), satisfiability, timeout and memory forwarding; invalid-engine behavior and failed-selection state. |
| `includes/triton/solverInterface.hpp`, `solverEnums.hpp` | Safe owned backend trait corresponding to all seven virtual operations; native statuses UNSAT/SAT/TIMEOUT/OUTOFMEM/UNKNOWN; feature-dependent solver kind values. |
| `engines/solver/solverModel.cpp`, `includes/triton/solverModel.hpp` | Value and shared variable ownership, ID/size/value/variable access, copy/assignment, equality and native rendering, including alias changes after model creation. The default native model's null-variable dereference is outside the safe typed facade. |
| `engines/solver/z3/z3Solver.cpp` | Single/multiple models and blocking clauses, logical-node validation, status of the first check, zero model limit, variable-free SAT, evaluation with concrete variable values, simplification, error text and resource limits. |
| `ast/z3/tritonToZ3.cpp`, `ast/z3/z3ToTriton.cpp` and matching headers | Every native conversion case, DAG/reference handling, variable identity/name and width, arrays, signed/unsigned bitvectors, quantifiers, LET/STRING behavior, concrete evaluation mode and reverse conversion into the original graph context. Preserve unsupported reverse-conversion errors. |
| `engines/solver/bitwuzla/bitwuzlaSolver.cpp`, `ast/bitwuzla/tritonToBitwuzla.cpp` and matching headers | Complete optional backend and forward conversion, model enumeration, evaluation, abort/termination behavior and platform-specific memory accounting. Preserve differences from Z3. |
| `context/context.cpp:210`, `:540-580`, `:1090-1173`, `includes/triton/context.hpp` | Missing-engine guard; selection/custom selection/instance/validity; all query/resource APIs; solver evaluation and Z3-only simplification; init/remove/reset/architecture changes and scoped callback callers. |
| Python solver/model bindings, `src/testers/unittests/test_solver.py` | Characterization seam and reachable errors. Python omits some native APIs, so add a native probe for custom backends, engine instance/validity and model copy/equality. Preserve the Python surface used for recorded observations. |

All implementation source rows except the last two are below `src/libtriton/`.
Inspect headers as well as implementations before changing their behavior.
Inventory completion requires the full source contract, rather than only the
finite scenarios below.

## Baseline and dependency findings

- No `.codegraph/` exists in Ferriton or the pinned source. The adjacent Triton
  checkout has an index but is not the pinned reference used by this port.
- [Native C analysis](solver-planning/analyze-native-c.json) is retained from
  `rust-anything analyze ... --lang c`. It reports six units, recommends the
  unrelated MD5 fixture, and marks five target/glue units `keep`; no units are
  marked blocked. It scans C/header files and omits the C++ Solver module.
  Its `start_here` and wave order therefore cannot schedule this migration.
  The native inventory above supplies the missing module boundary. Keep the
  original C++ reference and Python verification code in their source languages.
- The existing oracle has Z3, Bitwuzla and LLVM disabled. Loaded with the
  repository's Python 3.14.6, `SOLVER` exposes no backend constants,
  `getSolver()` returns 0, a true constraint gives `isSat() == False`, and
  `getModel()` returns `{}`. These are disabled-engine observations, not a
  solving baseline. Its `triton.pyd` SHA-256 is
  `1aab167d882f40eefcd1d958cc7252453d37d33caaeec07bb766d2a6dc24df62`.
- The shell's default Python is 3.12.9; it cannot load this Python 3.14 oracle.
  Use `rust/context-lea-planning/native-build/venv/Scripts/python.exe` for the
  retained oracle. New solver recordings must pin their interpreter, source,
  build configuration, solver libraries and DLL loading directories explicitly.
- Existing production `ArmContext` has no Solver state/API. Reuse
  `arm-context-core/src/lib.rs`, `engine_lifecycle.rs`,
  `ast-foundation-unit/src/port.rs` (also the binding-free AST core), and the
  existing symbolic variable/numeric cores. Add only narrow graph accessors
  needed to preserve variable handles and conversion; retain ownership and
  failure behavior.

| Dependency | Researched candidate | Fit and unresolved work |
| --- | --- | --- |
| Z3 Rust binding | [`z3` 0.25.0](https://crates.io/crates/z3/0.25.0), `z3-sys` 0.14.2; MIT; Rust >=1.88 | Partial until compiled and differentially checked. Safe API covers the required theories. `z3-sys` requires native Z3 >=4.13.3. The installed Python Z3 is 4.13.0 and cannot be assumed compatible. |
| Native Z3 | [Z3 4.13.3 Windows x64 release](https://github.com/Z3Prover/z3/releases/tag/z3-4.13.3) | A Windows x64 archive is available. Proposed initial pin: 4.13.3 for both the separate enabled oracle and Rust; verify its headers, import library, DLL and hashes in a build smoke test. Vendor/cache approved inputs for locked offline builds. Do not alter the retained disabled oracle. |
| Bitwuzla Rust binding | [`bitwuzla` 0.11.0](https://crates.io/crates/bitwuzla/0.11.0), exact `libbitwuzla-sys` 0.11.0; MIT; Rust >=1.85 | **Unknown platform fit**. Upstream safe binding requires native Bitwuzla >=0.11.0 and libclang. The runtime release must match the headers because C enum values may change. Prove Windows builds and pinned Triton C API compatibility before writing this backend. `bitwuzla-sys` is a different crate and is not this binding's dependency. |
| Native Bitwuzla | Same release as its Rust binding, subject to source/build smoke test | No compatible local installation was established. Meson/native SAT dependency and Windows termination behavior need validation. Failure here remains a module blocker; do not substitute Z3 under the Bitwuzla name or silently omit the backend. |
| Shared Rust graph/numbers | Existing Ferriton cores and `num-bigint` | Reuse. Model values must preserve up to 512 bits and shared variable metadata. No new bignum or expression system is needed. |

Dependency metadata and upstream binding build documentation were checked on
2026-11-26. No candidate dependency has been added or compiled. Registry/API
availability is evidence of a candidate, not proof of build or behavior fit.
rust-anything doctor reports all required tooling present; its optional `cc`
lookup does not establish whether these native MSVC builds succeed.

## Internal order within the one module

| Wave | Work | Evidence before proceeding |
| --- | --- | --- |
| 0 | Smoke-test and pin native libraries/bindings; build separate enabled reference(s) from the existing source pin; verify enabled constants and both backends. | Source/DLL/configuration fingerprints; native and Rust solve the same small formula. Resolve native compatibility failures before claiming backend support. |
| 1 | Create one module-level Python scenario adapter and a small C++ probe for native-only APIs; analyze and bridge the adapter with rust-anything; record original behavior twice, including test-suite calls. | Frozen inputs/recordings, error-site inventory and repeatability results before production edits. Original solver tests use x86; translate their architecture-independent assertions into ARM workloads and retain provenance. |
| 2 | Port model/interface/engine state and both backend conversions/query implementations, then integrate Context and lifecycle/scoped callers. | Focused source-derived Rust tests and native differential cases for each changed path; keep iterating inside this authorized module. |
| 3 | Complete the contract checklist, integration workloads and module-wide validation. | Build, exact diff, bridge-inclusive bench, shadow and gate; full affected and retained regression with current fingerprints and measured map. |

Prefer one binding-free `solver-core` crate only if needed to keep external
solver dependencies/features below Context. Use one module characterization
crate, not one crate per API. Put verification adapter logic in its generated
`src/port.rs`; keep generated wrappers tool-owned. Production conversion and
ownership code stays in the existing cores or the justified solver core.
Feature-disabled builds must continue to work without native SMT libraries.

## Acceptance and compatibility risks

- ARM/AArch64 public API workloads symbolize input, execute `x XOR 0x1234`,
  constrain the result to `0xdead`, and obtain input `0xcc99`; add a contradictory
  condition and obtain UNSAT. Model application and replay must hit the intended
  result/branch. Include Thumb and existing path constraints as callers.
- Exercise each forward conversion case with constant and symbolic inputs at
  relevant boundary widths through 512 bits. Cover shared DAGs, references,
  arrays, quantifiers, LET symbols, byte swaps, division by zero and signed
  limits. Compare conversion results/errors, not cached concrete evaluation
  as a replacement for solving. Cover every source-supported reverse case and
  its unsupported forms during simplification.
- Preserve zero-limit and variable-free behavior, status of the first check,
  per-call timeout overriding configured timeout, backend replacement resetting
  parameters, missing-engine guards, and state surviving failed selection.
  Custom backend ownership/drop/delegation needs a native probe and Rust tests.
- Z3 and Bitwuzla choose models differently. Pin versions, assert order,
  variable discovery and blocking-clause construction. Exact recordings must
  retain the observed model values and enumeration order. Do not sort away a
  vector difference, normalize a model, or accept another satisfying assignment
  as an exact match without an explicit compatibility decision.
- Solve duration is a real measured output, not deterministic ground truth.
  Record exact semantic fields separately from timing samples; expose actual
  elapsed milliseconds and validate its type/unit independently. Pinning clocks
  or hard-coding duration is not a valid implementation. If gate/recording tools
  require a timing-equivalence rule, resolve it explicitly before acceptance.
- Record reachable errors before the port. Native null dereferences, allocator
  exhaustion injection and previously excluded alias/reentry states remain
  outside the safe typed contract. Null query errors that the native backend
  explicitly handles stay in scope. No known difference or tolerance is approved.
- Timeout/OUTOFMEM cases need subprocess isolation and repeated native runs;
  resource-dependent outcomes cannot be assumed repeatable. Preserve the source's
  Windows/Unix distinction: Bitwuzla's `/proc/self/status` memory check is Unix-only.
  Do not silently add a Windows memory-limit behavior the source lacks.

## Test impact and one integration milestone

Engine/Context ownership changes affect lifecycle, architecture selection,
concrete-state transplantation, callbacks and scoped views. AST access and
conversion changes affect bitvectors, arrays, transforms, statements, predicates,
symbolic registries/variables, simplification and export. Solver queries consume
path constraints and both ARM execution architectures. Run those affected tests
and their recorded corpora during development, broadening immediately if shared
behavior changes or a failure reveals uncertain impact.

At the single module milestone, require the complete inventory to pass, new and
affected rust-anything build/diff/bench/shadow/gate checks, all retained corpora
with fresh before/after fingerprints, relevant four-mode shadows and native
probes, and workspace fmt/check/Clippy/tests/debug/release builds per
[delivery-plan.md](delivery-plan.md). Exercise disabled, Z3-only, Bitwuzla-only
and combined feature configurations. Use locked offline builds after fetching
and pinning the approved dependency inputs; preserve historical receipts.

Benchmark complete solve/enumerate/simplify caller fixtures with bridge costs
included, separating startup from repeated queries. Report measured slowdowns
as well as speedups. Refresh the measured port map and document feature/native
library setup. Delivery requires every in-scope backend and caller contract to
pass; no gate, diff, benchmark or Solver implementation success is claimed by
this planning document.
