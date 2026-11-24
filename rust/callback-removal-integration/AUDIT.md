# ADR-087 preservation audit

The [initial boundary](baseline.json) fingerprints 5,302 files before bridge
generation and production edits. Of these, 5,296 retain their exact bytes in
place. Six approved files have byte-identical before-images under `before/`:
workspace Cargo.toml/Cargo.lock, arm-context-core/src/lib.rs and the three
current migration documents MAP/HANDOFF/DECISIONS.

[implementation.patch](implementation.patch) shows only the new verification
workspace member/lock entry and the production scoped removal/cursor changes
relative to that boundary. Existing Cargo dependency entries are compared
structurally, not rewritten. New binding-free tests, the verification crate,
reference adapter and this checkpoint's evidence are additions.

The new adapter's [recording hashes](recording.json) retain the initial
cases.jsonl, recorded-from.json, generated Rust/Python wrappers and build
script. The initial generated manifest is archived in
[recorded-manifest.json](recorded-manifest.json); the live manifest adds only
the two source-aware size_sources entries naming its Python facade and native
observer. [generated.json](generated.json) freezes the generated shadow.
The reference adapter differs from the frozen planning adapter only in its
observer DLL path. No generated source, recording, known difference or
tolerance is altered to make a behavior case pass.

Every preexisting plan, observation, source pin, recording, wrapper/shadow,
implementation/test and historical verification receipt remains covered by
the initial boundary. New verification reuses historical replay helpers only
in memory, rebinding their preservation callback and handling all exports.
Older verifiers and reports keep their original boundaries and are not
resealed against the new production source.

The verifier checks all 39 source-lock entries, 52 researched native source
hashes, pinned checkout and cleanliness, frozen planning sources, observer
and dependency DLL hashes and the retained source-aware gate executable.
The measured map uses copied manifests/references under native-build to
preserve historical absolute roots and line-ending recording pins. No source
pin changes and no new fallback/whole-library equivalence claim are hidden
by relocation.

[validation.json](validation.json) records fresh full-workspace checks,
768 tests, all 45 retained native/Rust replays (75,760 cases), new-unit
4,685/4,685 diff, gate 12/12, four shadows, native complete-row checks,
24 separate parsing traps and measured fixture timings. It hashes the
current sources/tests, current migration documents and this checkpoint's
evidence. Production remains binding-free; no original binding activation
or new production dependency occurs.
