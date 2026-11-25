# BasicBlock implementation preservation

The user approved ADR-102 and its explicit Thumb/raw-Vec boundaries before
implementation. Claim `codex-basic-block-2026-11-24` is limited to the shared
BasicBlock value container, its verification seam and tests. Context block
decoding and memory filter/control-flow-stop overloads remain later units.

`baseline.json` fingerprints 6,785 entry files, including the uncommitted
ADR-100/ADR-101 work and all frozen ADR-102 planning. Six existing files may
change: the shared foundation implementation, root Cargo.toml/Cargo.lock
and the three tracking documents. `documentation-extension.json` separately
records the skill-required BasicBlock glossary mapping, with its exact
initial before-image checked against the unchanged entry baseline. These
seven files' entry bytes are below `before/`; all other 6,778 initial files
remain identical in place. No
existing file was reset, staged or committed.

The original C++ and native/dependency binaries remain pinned. The observer
is the unchanged ADR-102 DLL, with its C++/model/adapter/serializer/MSVC-header
fingerprints checked by the new verifier. Historical validation files and
verifiers retain their bytes and original scopes; replay mechanics are
rebound in memory under this checkpoint's preservation callback only.

Before production edits, rust-anything recorded 1,431 cases, including all
1,220 frozen planning inputs and their complete native outputs. Every frozen
observation is checked as an exact case member. `recording.json` fingerprints
the cases, original source receipt and generated bridge files; the original
manifest is archived before the documented size_sources addition. Existing
recordings and source-hash receipts are unchanged. There are no known-diff
waivers, float tolerances or result normalization.

The generated Python loader, Rust wrapper, build script, README, gitignore
and shadow retain exact hashes in `generated.json`. Only the new bridge's
port.rs and manifest dependencies are authored; production behavior resides
in the shared binding-free type. Cargo adds only the new verification
package and workspace membership, using existing dependencies. The production
dependency tree is checked for Python, PyO3 and observer packages.

The first exact diff and source-aware gate passed before the complete
checkpoint verifier was written. `snapshot.py` archives the actual observed
console gate checks, the tool's persisted diff and exact source fingerprints.
The initial unit phase uses `--reuse-tool-proof` only if every fingerprint
matches, avoiding redundant unchanged checks. Ordinary future verification
runs build/diff/gate again. The gate's local-lockfile warning is covered by
locked offline commands against the root workspace lockfile. Its error-case
scan sees an adapter which catches endpoint exceptions; both native endpoint
diagnostics are reached in frozen cases and independently tested in Rust.

All complete defined rows remain in native/Rust comparisons. Native copied
Instruction Thumb is uninitialized and never queried. Known Thumb rows
initialize slots after native reserve and query no newly copy-constructed
or reallocated suffix. Direct Rust tests establish the approved copied-false,
slot-assignment and Vec growth/move rules separately. Native self-assignment
is a no-op; the bridge represents that no-op without constructing impossible
safe-Rust aliases.

Seed operand/effect metadata remains native regression input to the independent
container-transition model. Finite fixtures do not establish arbitrary graph
lifetimes, allocation-exhaustion behavior, stream formatting-state/flush
parity or full library equivalence. Benchmark evidence includes fixture
setup, JSON, observations and bridge overhead and is not direct-method or
application timing. No original-source activation is included.

An initial benchmark overlapped retained replay; its exact data and log are
archived as `bench-during-retained-replay.json` and the corresponding log.
The final `bench.json` was measured again after replay completed, removing
that measurement concern. Only the final isolated measurement is reported
as the checkpoint timing.
