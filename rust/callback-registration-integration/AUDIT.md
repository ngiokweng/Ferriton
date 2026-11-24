# ADR-085 preservation and proof audit

The implementation follows the approved ADR-084 plan. Its production patch
adds six `CallbackContext` registration delegates and changes only the three
existing dispatch loops to use the live list length. Existing closure types,
callback IDs, lists, suppression, memory-read LEA refresh, errors, engines,
registry and mode state remain in place. Review the exact
[implementation patch](implementation.patch).

The initial boundary contains 5,115 tracked or untracked, nonignored files.
Of these, 5,109 remain byte-identical in place. The six approved existing
files have exact before-images: root Cargo.toml/Cargo.lock, Context source,
MAP.md, HANDOFF.md and DECISIONS.md. No other earlier artifact is modified.
The preservation verifier compares Cargo structures as well as bytes: one
new verification member/package, no existing dependency entry changes.

The frozen ADR-084 plan, observer/model, inputs, native observations and
planning receipt retain their bytes. Earlier reports and verifiers keep
their original preservation boundaries. This verifier reuses retained
replay/map mechanics only in memory, under this checkpoint's output root;
it does not patch or reseal historical evidence.

The new reference differs from the frozen adapter only in observer DLL
location. Initial cases, recorded source pin, generated lib.rs, Python
loader and build.rs are hashed in [recording.json](recording.json).
The original manifest is archived byte-for-byte before the source-aware
size_sources metadata is added; all its other data is unchanged. The
generated shadow is separately byte-checked in [generated.json](generated.json).
The verification Rust implementation lives only in the new unit's port.rs.

The source-aware gate checks both bridge exports and matches every 3,415
recorded case. Workspace validation checks the binding-free production
target and all verification targets, and audits its dependency tree for
Python/oracle transport dependencies. Every retained adapter is rebuilt
and freshly replayed against native and Rust. The map uses isolated copies
to recover historical line endings without changing recording source pins.

Complete native event/snapshot rows are checked against the frozen finite
source-derived model, with ten deterministic comparisons per scenario.
Twenty-four additive JSON traps have separate inputs/observations and
240 native deterministic comparisons. They do not modify the recording or
the frozen planning corpus. No behavior waiver or float tolerance is used.

The Rust adapter calls real production Context APIs, not the original
adapter, native observer or a hard-coded expected model. Temporary registry
copies expire before subsequent callbacks. The mutable-read refresh-failure
fixture consumes an actual pre-refresh operand clone inside the nested
register callback, avoiding a second borrow of an active mutable operand.
Its old LEA owner is already explicitly retained by the witness. No new
full weak-owner lifetime claim is inferred from this observation mechanism.

The 39 source-lock entries, 52 researched native sources, pinned checkout,
observer/dependency DLLs and source-aware gate executable are fingerprinted.
The [validation receipt](validation.json) records source/test/documentation
hashes and all measured results. No source binding activation, whole-library
lift, next unit, direct method speed or ARM application speed is claimed.
