# Concrete-state transplant and ARM callers

Complete under ADR-132; implemented by `codex-concrete-state-2026-11-26` under the user's continuation and
ADR-112. One capability includes owner/scoped state assignment, sparse physical
memory inspection, donor callback routing, native errors and ARM consumers.

Acceptance: prepare a donor register with 37 and a memory word with 5, transplant
into a destination containing unrelated symbolic state, then run a load/add/store
program and obtain 42. Preserve target Thumb/IT decoder state, target modes,
taint, variables and path history; clear its register/byte/aligned/array owners.
Copy physical memory exactly (including zero-valued defined bytes), registers
and exclusive tags independently. Concrete callbacks follow the captured donor
callback object; symbolic callbacks remain on the destination. Test chained
copies and subsequent donor changes, failure suppression, scoped callers,
wrapping addresses and architecture mismatches/unconfigured errors.

Production reuses existing cores without new dependencies. A retained Rc donor
makes native callback-owner lifetime safe; conflicting aliases return a Rust
ownership error under existing alias boundaries. Native source, bindings and
historical recordings remain intact. No solver/LLVM, DOT, tolerance, known
difference, activation or release-target changes.

Impact: physical CPU copying in both architectures, Context concrete callback
dispatch, block simplification callback provenance and symbolic concretization.
During development run focused transplant and block simplification tests and
native diff. At the integration milestone run affected retained gates, all
native/Rust corpora, shadows, workspace fmt/check/Clippy/tests/debug/release,
measured map, dependency audit and bridge-inclusive benchmark. Bind evidence
to final source, recordings and DLL hashes; retain historical receipts.
