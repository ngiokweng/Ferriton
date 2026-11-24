# ADR-077 preservation audit

The user approved [ADR-076](../memory-allocation-plan.md). Claim
`codex-memory-allocation-2026-11-24` completes one instruction memory
allocation unit. [Validation](validation.json) |
[Implementation](../memory-allocation-unit/CHECKPOINT.md).

## Initial boundary

baseline.json hashes 4,393 preexisting tracked/untracked nonignored files,
including prior dirty work and frozen ADR-076 evidence. Seven approved files
have exact before-images: Cargo.toml, Cargo.lock, rust/arm-context-core/src/lib.rs,
rust/ast-foundation-unit/src/port.rs, MAP.md, HANDOFF.md and DECISIONS.md.
The other 4,386 artifacts retain their exact bytes in place. GLOSSARY.md,
all old verifiers and the historical root PORT_MAP.md are unchanged.

The verifier checks every initial hash and before-image, all 39 source-lock
entries and 51 researched native sources, the pinned clean native checkout,
native/observer dependency DLLs and source-built gate executable. Historical
validation reports retain their original document hashes and are not resealed.
Focused lifetime evidence is additive under lifetime/: source, exact native
rows, independently derived assertions, binary identities and provenance are
frozen, with ten fresh comparisons per scenario on reproduction.

## Recording and implementation

The reference facade differs from the frozen adapter only in its DLL path.
Before production edits, rust-anything recorded 5,232 frozen inputs and
211 generated cases, totaling 5,443. recording.json seals cases.jsonl,
recorded-from.json, generated lib.rs, build.rs, loader and original manifest.
recorded-manifest.json preserves that manifest; only two explicit source-size
paths may differ in the current manifest. No recording or generated binding
is altered to make a mismatch pass.

implementation.patch compares the two production files and Cargo files to
their approved before-images. Cargo adds only ferriton-memory-allocation
and its workspace membership. Existing production dependencies are unchanged.
The Context operation uses short staged allocations and installations, with
a pure AST helper for instruction store indices. Callback-free registry and
seeding behavior stays separate. Seven new core integration tests need no
Python, native library or binding dependency. Three verification tests include
all 16 native lifetime witnesses, comparing every row through public APIs.

Retained instruction-memory-write case 813 exposed premature validation when
reconstructing a zero-size operand for aligned caching. Reusing the existing
cache insertion with the supplied operand restores its allocation, store effect
and raw-write error timing. The new zero-size regression test covers both
architectures and all aligned/array combinations; the recording is unchanged.

The fixture implements observations with the existing Rust cores. It does
not load Python/native observations as its runtime implementation. Its 64
array write-failure retries reproduce an out-of-scope native automatic
concretization tail using existing primitives. This is expressly fixture
behavior: production automatic concretization is still callback-free.

## Measured results

- New diff 5,443/5,443; source-aware gate 12/12; four shadow modes each
  replay every case with zero mismatches.
- Native matrix: 5,120 scenarios ten times, 2,560 exact direct/wrapper pairs,
  129,168 explicit invariant assertions over 375,744 rows per pass. All new
  recorded cases also replay freshly against native code.
- Lifetime matrix: 16 scenarios, 160 fresh comparisons, 244 complete-row
  assertions and 1,580 scalar fields per pass; every Rust row matches.
- Retained: 40 rebuilt adapters, 54,210 native and Rust cases. The map has
  41 adapters and 59,653 cases, retaining recording source pins.
- Workspace fmt, locked offline all-target check, warnings-denied Clippy,
  722 tests, debug and release builds pass.
- Fixture benchmark: 487.22 us native versus 280.70 us Rust, 1.74x including the bridge. These are fixture timings including the bridge, with no ARM
  execution or application-performance claim.

Map generation uses isolated copies; line-ending recovery changes only those
copies. validation.json seals current documentation, source/tests and measured
evidence. Only explicit model assertions and the focused lifetime rows are
independent derivations; other observations remain native regression evidence.
The array lifetime witness cannot distinguish equivalent ownership during an
unobserved callback-free gap. Rust borrow conflicts keep explicit errors.
There is no behavior waiver, tolerance adjustment, source activation,
subsequent unit or complete-public-API equivalence claim.
