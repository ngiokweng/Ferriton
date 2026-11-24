# Register allocation implementation audit

The user approved ADR-068's bounded instruction register allocation plan.
The production patch reuses the existing staged allocator, releases the
native-equivalent insertion temporary before assignment, and reacquires
canonical parent metadata after callbacks. The existing raw-write and live-ID
attachment continuations remain shared with the previously verified core.

`register-allocation-unit/verify.py` checks the initial 3,703-file boundary
without refreshing its hashes: 3,697 prior files stay unchanged in place and
six approved paths have exact before-images. Those paths are Cargo.toml,
Cargo.lock, arm-context-core/src/lib.rs and the current MAP/HANDOFF/DECISIONS.
The frozen ADR-068 plan, old observers, source locks, generated wrappers,
recordings and existing dirty work remain preserved. Cargo adds only the new
verification bridge package; all earlier package entries and production
dependency manifests remain unchanged.

The copied native reference differs from the frozen planning facade only in
its DLL location. All 1,361 cases, recording provenance and generated bindings
were preserved before production edits. The new manifest's only post-recording
change is `size_sources`, identifying that facade and its frozen C++ observer.
No known-difference exception, tolerance or recorded expectation was changed.

The new unit matches 1,361/1,361 cases, gate 12/12 and four shadow modes with
zero mismatches. Workspace format, locked offline all-target check,
warnings-denied Clippy, 676 tests, debug modules and release build pass.
All 36 retained adapters freshly replay 44,431 cases against native code and
rebuilt Rust. Isolated copied manifests/sources produce a measured map of
37 adapters and 45,792 cases without changing original roots or source pins.
Historical diff receipts in that map are distinguished from fresh native/Rust
replay results in validation.json.

The original 1,080-scenario observer and finite model are unchanged. Six new
native witnesses cover existing-owner replacement during insertion reads,
owner removal/replacement during writes, captured values and same-kind
suppression. The supplemental observer retains a copied shared owner before
removal; passing the register slot's reference directly would invalidate that
reference when removal clears the slot. Its initial unfrozen transport issue
was corrected before sealing observations. All six final scenarios repeat
ten times against independent finite expected rows. Rust tests cover the
corresponding states and explicit instruction borrow errors.

The fixture benchmark is 167.98 us native versus 18.53 us Rust, 9.07x,
including the bridge, scenario setup and output. This does not measure ARM
execution or general application performance. The source-aware gate counts
490 Rust lines against 225 Python/native observer lines; no check is disabled.
The source checkout, native DLLs and audited gate executable are fingerprinted.

Reproduce using the isolated Python 3.14.6 PATH setup in
[CHECKPOINT.md](../register-allocation-unit/CHECKPOINT.md). Build the supplemental
observer first, then run the verifier's workspace, retained, unit, bench and
report phases in separate processes. Earlier verifiers retain their historical
preservation boundaries and are not edited to accept this unit.

No source activation, subsequent unit, new production dependency, alternate
evaluator or unsafe Rust is included. Register symbolization and the remaining
implicit allocation hooks still need separate plans. Native undefined behavior
and ADR-029's pointer-order exclusions remain in force; finite witness results
do not establish complete public API/application equivalence.
