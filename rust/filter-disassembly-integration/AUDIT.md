# Mutable-filter implementation preservation audit

The approved ADR-108 implementation entry boundary fingerprints 7,206
existing non-ignored files and records the dirty git status in baseline.json.
Seven approved files have exact before-images: Cargo.toml, Cargo.lock,
arm-context-core/src/lib.rs and MAP/HANDOFF/DECISIONS/GLOSSARY. All other
7,199 prior files retain their bytes, including frozen planning, previous
uncommitted changes, cases/generated bindings and historical verifiers.

The native reference is an exact copy of the frozen adapter with only its
relative DLL location adjusted. An initial recording used system Python
3.12 and failed to load the Python-3.14 native observer; its artifacts are
retained under failed-runtime-recording as rejected diagnostics. The accepted
recording uses isolated Python 3.14.6, has 3,718 non-throwing cases and includes
all 3,507 frozen observations. Its source/binding/case fingerprints were
sealed before production edits and are verified on each reproduction.

The only manifest extension is size_sources, recorded separately from its
original before-image. Generated lib.rs, wrappers and build.rs remain
tool-owned and unchanged. Shadow bytes are fingerprinted at generation.
Cargo adds only the new verification package using existing dependencies;
the production dependency tree remains binding-free.

The verifier checks pinned original C++ commit/worktree/source hashes,
native Triton/Capstone DLLs, retained serializers/checker, observer source/DLL
and audited rust-anything executable. It replays all 56 retained adapters
freshly and measures the 57-adapter map through isolated reference/manifest
copies without changing original recording source pins or old verifiers.

validation.json records actual unit/workspace/regression/benchmark output,
the precise production/Cargo patch and source/document fingerprints. The
approved safe copy/capacity/Vec boundaries are reported explicitly. No float
tolerance, known difference, waiver, source activation, allocator-exhaustion
equivalence or application-speed improvement is claimed. Native/tool rebuilds
need separately audited artifacts; never reseal a historical boundary.
