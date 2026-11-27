# Complete Synthesis module checkpoint

Delivered under ADR-141, 2026-11-27, following the approved
[complete module plan](../synthesis-plan.md). Claim
`codex-synthesis-2026-11-27` is complete; no next module is claimed.

The binding-free `ferriton-synthesis-core` implements the direct synthesizer,
result ownership, oracle helpers and all 760 original oracle samples. Its unary,
binary, constant, opaque and iterative children passes reuse the shared AST,
symbolic allocator and Solver. Owner/scoped ARM Context APIs and a runnable
ARM32/Thumb/AArch64 example complete the production integration. A separate
generated Python adapter records observations; production has no Python or
original Triton fallback. Existing native SMT libraries remain dependencies.

| Approved contract | Implementation and evidence |
| --- | --- |
| Constructor, defaults and direct-engine state | Borrowed shared registry, independent solver, persistent substitution maps; native probe and public core tests compare ID reuse with fresh Context calls. |
| Result ownership and time | Optional shared graph owners, independent copied scalars, all setters/getters, null failed output, actual elapsed integer milliseconds; 15 native assertions, core tests and nine live clock samples per implementation. |
| Unary/binary oracles | Three unary and sixteen binary operators, native numeric ordering, all 760 exact samples, widths/guards/output widening, saved values and native partial-error state. |
| Constant and opaque passes | Native six-candidate order and universal quantification; all flags and relevant widths through 512 bits; Z3-only compile gating and separate solver ownership. |
| Children and substitution | Iterative traversal, graph identity, reference unrolling, equal-hash reuse, temporary ID consumption and defined persistent-engine sequences. |
| Mutable tables and entry helpers | Process-wide `Arc<RwLock<OracleTables>>`, isolated shared tables, ordered maps, entry/encoding types and identity comparator; native mutation errors and Rust cross-thread sharing checks. |
| Context and real callers | Owner/scoped APIs, missing-symbolic guard, removal/reinitialization, shared variables and instruction-produced ASTs consumed through symbolic assignment on ARM32, Thumb and AArch64. |
| Original examples and input preservation | Twelve unchanged original MBA output assertions; exact graph text, hashes, widths, levels, types, values, IDs and reevaluation in the differential corpus. |

All **1,068/1,068** native-recorded cases match exactly. Gate passes **14/14**;
old/shadow/new/original-override each pass every case, with **zero mismatches**.
The original 1,009 recorded cases remain an exact byte prefix. No expected
output, tolerance, known difference or semantic normalization is introduced.

All **85** retained adapters match **344,217** cases against both the original
and rebuilt Rust. The final replay matches **345,285** cases across **86**
adapters. Source, recording and DLL fingerprints remain identical before/after
replay. The measured map includes all 86 adapters with unchanged original pins;
these finite observation seams do not imply whole-library completion.

Workspace fmt/check, warnings-denied Clippy, **1,357** tests and Debug/Release
builds pass locked and offline. Synthesis core, Solver core and Context pass
Clippy/tests with no backend, Z3-only, Bitwuzla-only and both backends.
Seven affected gates pass: AST foundation, engine lifecycle, symbolic
simplification, concolic, IR builder and libc stubs each pass 12 checks;
Solver passes 14. The baseline preserves **10,114** files or approved exact
before-images, all historical receipts and existing dependency versions/checksums.

The complete-case bridge benchmark measures **3.355 ms** native versus
**3.422 ms** Rust (**0.980x**): Rust is approximately **2% slower** in this run.
Separate alternating warmed subsets, nine repetitions each, measure:

| Successful path | Native ms/call | Rust ms/call | Native/Rust |
| --- | ---: | ---: | ---: |
| Oracle | 0.527 | 0.213 | 2.476x |
| Constant | 10.183 | 9.839 | 1.035x |
| Opaque | 9.409 | 8.885 | 1.059x |
| Children | 4.755 | 4.536 | 1.048x |

These finite fixtures include observation transport and the bridge. Different
case weighting/warmup explains why subset timings cannot replace the complete
corpus result; no application-speed claim is made. The overall slowdown is
disclosed and no source-language replacement is activated.

Production defaults to no SMT backend. Enable `z3` for constant and opaque
passes; unary/binary/children passes also work without it. Synthesis uses its
own default solver, independently of Context's solver selection/settings.
Validation targets Windows x64 MSVC, Rust/Cargo 1.100.0, native Z3 4.13.3 and
Bitwuzla 0.11.0. Use the existing pinned native environment and matching Z3 header.

The native algorithm is a finite-sample heuristic, not an equivalence proof.
Arbitrary dangling/null graphs and existing foreign-owner/lifecycle/reentry
boundaries remain excluded. A native direct engine with retained substitution
maps can dereference null on a later no-result call; that undefined sequence
is outside compatibility, while Rust safely retains a null output. Other defined
direct reuse sequences are tested. Whole-library migration, LLVM, x86 execution
and additional release targets remain incomplete.

[Contracts and build](../research/synthesis-contracts.md) |
[Validation](../synthesis-integration/validation.json) |
[Diff](../synthesis-integration/diff.json) |
[Gate](../synthesis-integration/gate.json) |
[Shadows](../synthesis-integration/shadows.json) |
[Affected gates](../synthesis-integration/affected-gates.json) |
[Final replay](../synthesis-integration/final-rust-replay.json) |
[Coverage](../synthesis-integration/coverage.json) |
[Benchmark](../synthesis-integration/bench.json) |
[Workload samples](../synthesis-integration/bench-workloads.json) |
[Native-only probe](../synthesis-integration/native-probe.json) |
[Live timing](../synthesis-integration/timing.json) |
[Measured map](../synthesis-integration/PORT_MAP.md).

Reproduce from the prepared repository:

```powershell
. ./rust/solver-fixtures/dev-env.ps1
python rust/synthesis-unit/verify.py
```

The driver includes all milestone phases, coverage inventory, warmed samples,
live timing and the binding-free ARM example. Individual `--phase` runs are
available; replay resumes only receipts with identical source/recording/DLL
fingerprints. Successful verifier versions are archived, preserving runner-only
repairs. Retained gates use their audited size_sources-aware runner; the new
gate uses the existing strict rust-anything 5.0.0 tool. Every check remains active.
