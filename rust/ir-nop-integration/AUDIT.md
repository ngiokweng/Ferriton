# NOP/common IR implementation preservation audit

The approved ADR-110 implementation entry boundary fingerprints 7,351
existing nonignored files and records the dirty git status in baseline.json.
Eight approved files have exact before-images: Cargo.toml, Cargo.lock,
arm-context-core/src/lib.rs, ast-foundation-unit/src/port.rs and
MAP/HANDOFF/DECISIONS/GLOSSARY. All other 7,343 prior files retain their
bytes, including frozen planning, previous uncommitted changes, cases,
generated bindings and historical verifier boundaries.

The native reference is an exact copy of the frozen planning adapter with
only its relative DLL location adjusted. Isolated Python 3.14.6 recorded
3,087 cases, including all 2,876 frozen planning inputs. Reference, cases,
recording pins and generated bindings were sealed before production edits.
Each verifier phase checks those fingerprints and the production source's
recording-time hash against its exact entry before-image.

The only manifest extension is size_sources, checked separately against
the original generated manifest. Generated lib.rs, wrappers and build.rs
retain their bytes. The generated shadow is also fingerprinted. Cargo adds
only the new verification package using existing dependencies. Production
reuses the existing binding-free CPU/AST/symbolic/taint/modes cores; the
small EffectSet retention API preserves existing identities and owners.

The verifier checks original C++ commit
0ff0315021c416995e169334b25eb84f818caaeb, worktree/source hashes, native
Triton/Capstone and observer DLLs, observer/corpus/serializer sources and
the audited rust-anything executable. Historical replay helpers are loaded
and rebound in memory; their files and receipts are never rewritten. New
map measurements use reference/manifest copies under this checkpoint,
preserving every original recording source pin.

validation.json binds the observed gate/diff, full retained replay,
workspace checks, benchmark, production/Cargo patch, sources, documents
and auxiliary artifacts to their fingerprints. Compilation and DLL-loaded
verification run in separate processes. Ordinary reproduction runs a fresh
build/diff/gate; optional proof reuse requires exact compiled-source hashes.

The compared contract covers only owner NOP/invalid-type execution with
the approved non-NOP diagnostic, fallible handle-borrow boundary and prior
16-byte processing guard. Complete native output is retained without row
masking. Shared native primitives limit model independence as described in
the frozen MODEL-REVIEW.md. No float tolerance, known difference, waiver,
source activation, allocator-exhaustion equivalence or application-speed
claim is introduced. Native/tool rebuilds require separately audited
artifacts; never reseal a historical boundary.
