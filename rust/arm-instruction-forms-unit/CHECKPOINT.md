# ARM instruction-form compatibility checkpoint

Status: complete, 2026-11-27, under ADR-143. Claim
`codex-arm-instruction-forms-2026-11-27` is closed. No next module is claimed.

The compatibility boundary is Triton
`0ff0315021c416995e169334b25eb84f818caaeb`: 175 AArch64 and 92 ARM32/Thumb
dispatch routes and their source-defined forms, aliases, errors and shared
instruction/block callers. This does not extend the supported ARM ISA beyond
the pinned native implementation. Production reuses the binding-free Context,
CPU, symbolic, taint and AST cores without a Python or original fallback.

Production fixes preserve native undefined-instruction faults after common IR,
handler-specific modified-immediate diagnostics, REV16 width errors after its
operand read, and AArch64 zero/overflow/wrapping field boundaries with native
partial effects. Public Rust regression tests cover diagnostic staging, read
effects and cleanup of stale expressions. No original recording, tolerance,
known-difference exception or historical successful receipt is changed.

Current verified evidence:

- 33,278 exact new cases from 10,748 immutable programs, including 33,067
  structured native preflight cases and 211 generated invalid requests.
  Every recording repeats exactly; all previous corpus prefixes are preserved.
- All 267 routes have witnesses. Instrumented original replay matches all
  33,278 outputs, hits 712/717 trace points and records both outcomes of all
  278 instruction-dependent predicates. Six additional null-dependency
  predicates are Context ownership invariants. Five defensive helper labels
  are preempted or unreachable through these public APIs; the manifest gives
  exact call-path reasons. These are explicit dispositions, not coverage hits.
- Six unchanged original tests pass. Nineteen actual concrete XTN calls have
  114 Rust caller replays; original symbolic/taint and exclusive-memory tests
  also pass. All AArch64/ARM/Thumb multi-instruction programs replay through
  owner/scoped processing and prepared instruction/block routes.
- New gate 14/14, exact diff 33,278/33,278 and all four shadow modes pass.
  Eight independent LLVM/Z3/Bitwuzla combinations pass. Workspace
  fmt/check/Clippy, 1,368 tests and Debug/Release builds pass.
- Full-corpus bridge-inclusive benchmark: 618.503 microseconds native,
  394.970 microseconds Rust, 1.566x in this run. This is the scenario workload
  including state observation, not an application-wide speed claim.

All 24 affected retained gates pass. All 346,766 retained cases across 87
adapters match independently executed native and rebuilt Rust results. The
complete 88-adapter replay totals 380,044 exact cases, with source, recording
and DLL pins. The 10,767-file baseline, all recording prefixes and existing
dependency versions/checksums are preserved.

[Final validation](../arm-instruction-forms-integration/validation.json)
binds the completed module to its sources, documents and verification versions.
Historical gates retain their audited `size_sources`-aware runner and original
size budget; Solver/Synthesis/LLVM and the new module use the existing strict
runner. Runner-only receipt-resume repairs preserve archived verifier versions
and require identical production, recording and DLL bytes. No check is waived.
The [form manifest](../arm-instruction-forms-integration/form-manifest.json),
[branch witnesses](../arm-instruction-forms-integration/native-branch-witnesses.json),
[native artifact pins](../arm-instruction-forms-integration/native-artifact-pins.json)
and [recording seal](../arm-instruction-forms-fixtures/recording-seal.json)
retain exact evidence and native/assembler limitations. Validation is on the
existing Windows host; no new platform or source activation is claimed.

Reproduce with the retained environments:

```powershell
python rust/arm-instruction-forms-archive/evidence.py
. rust/llvm-fixtures/dev-env.ps1
& rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe rust/arm-instruction-forms-unit/verify.py
```

Do not regenerate expected outputs to accommodate a Rust mismatch. The fixture
generation scripts preserve successive immutable prefixes and record native
outputs independently before Rust replay. Native prepared metadata helpers
must be built with the retained Python 3.14 interpreter.

Oversized raw recordings and their before-images are stored byte-exactly in
[compressed archives](../arm-instruction-forms-archive/RESTORE.md). Restore
missing recordings before verification; archive checks refuse to overwrite
different existing bytes. Local raw files remain available and ignored by Git.
