# ADR-073 preservation audit

The baseline was captured before reference copying, bridge generation or
production changes. It records 4,049 files from the existing dirty workspace.
The verifier checks 4,041 of them in place and eight exact approved
before-images in `before/`: Cargo.toml, Cargo.lock, MAP.md, HANDOFF.md,
DECISIONS.md, GLOSSARY.md and the two shared production source files.
It does not reset or replace earlier dirty work.

The workspace adds only `rust/memory-symbolization-unit`. The lockfile adds
only `ferriton-memory-symbolization`; every previous package and dependency
remains identical. Production dependencies are unchanged and their normal
dependency tree contains no verification crate or Python/native observer.

The reference is a copy of the frozen adapter with only its observer DLL
path changed. Bridge generation and recording precede production edits.
`recording.json` pins the reference, 3,819 cases, recorded source identity,
generated lib.rs, Python wrapper, build.rs and scaffolding. The original
manifest is archived before adding the source-size declaration; generated
bindings are unchanged. No case, expected output, known-difference waiver
or float tolerance has been changed.

The gate's size declaration includes the Python facade and the unchanged
native C++ observer that defines its observable behavior. This source-aware
tool is the retained, hash-checked executable from context-lea-integration;
no historical tool or verifier is patched. The root workspace lockfile and
locked offline checks establish reproducibility for the shared workspace.

All 39 source-lock entries, 50 researched native-source fingerprints, pinned
checkout identity and native/observer DLL hashes are checked. The complete
ADR-072 plan, model, inputs, observations, supplements and verification scripts
remain inside the initial preservation boundary. Supplemental DLL identities
and their source receipts are checked again before fresh native replay.

New implementation is limited to the two shared production files, one
binding-free test file and one verification crate. A mutable memory-read
registration API shares the existing list while preserving the old callback
signature. The scoped callback-free memory-value helper supports the native
write-callback witness without broadening this unit into general variable
value-update hooks. Caller-held mutable variable borrows are explicit Rust
errors and are not presented as native RefCell-equivalent behavior.

`implementation.patch` is generated from this checkpoint's exact before-images,
so it contains only this unit's production/Cargo edits. `validation.json`
hashes current sources, tests, documentation and evidence. The measured map
uses isolated reference/manifest copies, recovering historical LF/CRLF
recording pins only in those copies; original roots and recordings remain
unchanged. No source binding is activated or subsequent unit implemented.
