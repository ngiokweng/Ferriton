# Complete Solver module checkpoint

Delivered under ADR-140 and the approved [Solver plan](../solver-plan.md),
2026-11-27. Claim `codex-solver-2026-11-26` is complete; no next module is claimed.

The binding-free Solver core implements engine/model/interface ownership,
custom backends, Z3 and Bitwuzla conversions and queries, resource parameters,
concrete evaluation and Z3 simplification. ARM Context and scoped callbacks
expose the complete integration. Models retain the existing variable handles;
simplification rebuilds into the existing AST context. Native Z3 and Bitwuzla
remain dependencies through safe Rust bindings. Production has no Python or
original Triton fallback.

All **6,026/6,026** native-recorded Solver cases match exactly. Gate passes
**14/14**; old/shadow/new/original-override each pass every case, with
6,026 Rust comparisons and zero mismatches in shadow mode. All **84** retained
adapters match **338,191** cases against both the retained native oracle and
rebuilt Rust libraries. The final build therefore matches **344,217** cases
across **85** adapters. Source, recording and DLL fingerprints are checked
before and after replay. The initial 5,046 Solver cases remain an exact prefix.

Workspace fmt/check, warnings-denied Clippy, **1,347** tests and Debug/Release
builds pass locked and offline. Solver core and Context pass Clippy/tests with
disabled, Z3-only, Bitwuzla-only and combined features. Six affected gates
(AST foundation, engine lifecycle, symbolic simplification, concolic, IR
builder and libc stubs) pass all 12 retained checks apiece in independent copies.
The preservation check retains 9,922 tracked baseline files or approved exact
before-images and every pre-existing dependency version/checksum.

ARM32, Thumb and AArch64 execute the XOR workload, solve input `0xcc99` for
result `0xdead`, apply the model through the shared graph and reject a
contradictory path constraint. Native probes and typed tests cover model
copy/alias behavior, custom dispatch/ownership, null validation, zero model
limit, first-check status, actual time, timeout override/recovery, Z3 memory
termination and Bitwuzla's ignored Windows memory limit. Default-model null
dereferences and native leaked-owner lifetime after Context destruction retain
the existing safe-facade/lifecycle boundaries.

The complete recorded-call benchmark, bridge included, measures **3.398 ms**
native versus **3.345 ms** Rust (**1.016x**, effectively similar in this run).
A separate warmed sample of nine calls per supported backend/operation at
8/65/512-bit widths includes actual multi-variable enumeration. Its Z3
simplification result is **3.360 ms** native versus **6.166 ms** Rust:
**0.545x**, or **1.84x slower**. Other sampled operations measure 1.03–1.45x.
These are finite caller fixtures, not application-speed or isolated API claims.
Cold initialization plus the first query is recorded separately. This migration
is delivered with the simplification slowdown disclosed and no source-language
activation.

The validated target is Windows x64 MSVC, Rust/Cargo 1.100.0, native Z3 4.13.3
and Bitwuzla 0.11.0. Both features default off in production libraries; combined
features select Z3 first. Header generation must use the pinned Z3 header:
the binding's default generated enum set belongs to a newer native release.
New native dependencies are rebuilt in the ignored local cache. The historical
solver-disabled Python 3.14.6 oracle is unchanged; Solver observations use a
separate both-enabled Python 3.12.9 build. Other platforms were not validated.

Solver's independent rust-anything 5.0.0 includes a strictly checked caught-raise
coverage supplement: the original raise line must execute on an unchanged case
whose return matches its recording. Four probe tests reject false coverage.
Retained adapters use their existing fingerprint-verified 3.3 runner, which
supports their declared native `size_sources`. Every gate remains active;
originals, expectations, historical receipts and size budgets are preserved.
Runner-only repeatability/tool-selection repairs retain the exact verifier
version used by each successful phase. See the contracts for details.

[Contracts and build](../research/solver-contracts.md) |
[Validation](../solver-integration/validation.json) |
[Diff](../solver-integration/diff.json) |
[Gate](../solver-integration/gate.json) |
[Shadows](../solver-integration/shadows.json) |
[Affected gates](../solver-integration/affected-gates.json) |
[Final replay](../solver-integration/final-rust-replay.json) |
[Coverage inventory](../solver-integration/coverage.json) |
[Benchmark](../solver-integration/bench.json) |
[Operation samples](../solver-integration/bench-workloads.json) |
[Measured map](../solver-integration/PORT_MAP.md) |
[Native build](../solver-integration/native-build.json).

Reproduce from the prepared repository:

```powershell
. ./rust/solver-fixtures/dev-env.ps1
python rust/solver-unit/verify.py
python rust/solver-integration/inventory.py
python rust/solver-integration/bench-workloads.py
```

The build guide covers missing native inputs and independent tool preparation.
`--phase replays` resumes only receipts with identical source, recording and
artifact fingerprints. Whole-library migration, LLVM, x86 execution, additional
release targets and the existing alias/ISA boundaries remain outside this module.
