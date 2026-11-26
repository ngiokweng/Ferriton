# Concrete-state transplant and ARM consumers

Concrete-state transplant and ARM consumers are complete under ADR-132 and
`codex-concrete-state-2026-11-26`. Owner/scoped APIs copy physical registers,
sparse memory and exclusive tags, clear destination symbolic bindings and run
ARM32/Thumb/AArch64 consumers. The binding-free example imports register 37
and memory 5, then executes a load/add/store program producing 42.

All 2,596 new native cases match, gate passes 12/12 and four shadow modes
have zero mismatches. All 77 retained native/Rust corpora freshly match
308,798 cases. The unchanged final build matches 311,394 cases across
78 adapters, bound to source, recording and DLL hashes before/after
replay. All 21 affected gates, workspace fmt/check, warnings-denied Clippy,
1,270 tests and debug/release builds pass. Twelve public tests include 18
independent ARM integer workloads; native snapshots add 9,468 independent checks.

Complete fixture timing is 857.980 us native versus
250.037 us Rust (3.43x), including setup, symbolic
state, transplant, execution, observations, JSON and bridge. This does not
establish isolated API or application speed.

Assignment retains target Thumb/IT decoder state, modes, variables, paths,
taint and symbolic callbacks. Concrete accesses follow the callback object
captured from the source CPU, including chained copies, late registration,
donor changes and suppression on callback failure. Physical state is independent.
The safe Rust API retains its donor with Rc and reports conflicting borrows.
Pending register reads retain a physical snapshot if their CPU is replaced;
the finite recorded observations match, without a general guarantee for native
callbacks that destroy a suspended CPU or arbitrary lifecycle aliases.

The initial missing Python-method corpus remains an exact byte prefix; the
complete observer supplements it. Both native recordings were repeated twice.
Callback fixtures were separated from exported observers and both corpora were
rerecorded natively with every expected byte unchanged. Earlier artifacts,
source pins, generated bindings and receipts remain intact. No new production
dependency, tolerance, known difference, activation or historical gate waiver.

Whole-library migration remains incomplete. Existing instruction-form,
lifecycle/alias, solver/LLVM, DOT and release-target boundaries remain. This
capability claim is complete; no capability is currently claimed. Continue
with one coherent capability under ADR-112.

Implementation: `arm-context-core/src/concrete_state.rs` provides owning/scoped
state transplant, sparse physical memory and exclusive-tag APIs. CPU copy-into
methods preserve local decoder state; existing snapshot semantics are unchanged.
Concrete dispatch selects the captured callback object directly instead of
following that Context's later CPU routing. Block simplification uses the same
captured origin. Architecture replacement resets concrete callback provenance;
reset and clear retain native callback-pointer behavior.

Finite native coverage: three ARM execution modes, three target memory modes,
three input values, five hook settings, four copy/replacement actions and owning
or scoped entry, plus mismatch/unconfigured and transport cases. Public tests
also cover vectors/system registers, active IT state, wrapping zeros/tags,
retained AST/variables/path/taint, safe donor lifetime, callback-owner cycles,
block simplification and suspended read replacement. This is not all-encoding,
hardware or arbitrary native alias conformance.

The native Python binding omits `setConcreteState`, sparse physical memory and
exclusive-tag methods; the new C++ observer forwards to the pinned implementation.
The initial observer reached a missing path-count Python method inside its
snapshot. Its results are preserved; a second complete observer uses the public
path-vector length. Extracting caught callback failures into a separate fixture
module avoids attributing their exceptions to the public observer; both original
recordings were independently recreated with identical bytes and provenance.

Production sources were detached from historical staging hardlinks before edits.
All historic artifacts are checked against entry hashes or saved before-images.
No earlier receipt is overwritten to claim it proves this capability. Native
and Rust replay workers bind every resumable receipt to a complete source,
recording and DLL fingerprint and check that fingerprint after the full run.

[Plan](../concrete-state-plan.md) |
[Contracts](../research/concrete-state-transplant-contracts.md) |
[Validation](../concrete-state-integration/validation.json) |
[Gate](../concrete-state-integration/gate.json) |
[Diff](../concrete-state-integration/diff.json) |
[Coverage](../concrete-state-integration/coverage.json) |
[Final replay](../concrete-state-integration/final-rust-replay.json) |
[Affected gates](../concrete-state-integration/affected-gates.json) |
[Shadows](../concrete-state-integration/shadows.json) |
[Preservation](../concrete-state-integration/preservation.json) |
[Measured map](../concrete-state-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/concrete_state.rs).

Run the binding-free example:

```powershell
cargo run -p ferriton-arm-context-core --example concrete_state --locked --offline
```

Reproduce the integration milestone:

```powershell
$statePython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
$env:PYTHONUTF8 = '1'
& $statePython rust/concrete-state-unit/verify.py
```

Use `--phase replays` to resume source-bound native/Rust corpus checks. Any
source, recording or DLL change invalidates earlier per-unit replay receipts.
