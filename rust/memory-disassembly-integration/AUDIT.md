# ADR-101 preservation and implementation receipt

[Baseline](baseline.json) captures all 6,648 initial tracked/untracked files,
including the already dirty ADR-100 planning checkpoint. Seven existing
paths have exact before-images under `before/`: Cargo.toml, Cargo.lock,
MAP.md, HANDOFF.md, DECISIONS.md, arm-context-core/src/lib.rs and
arm32-unit/src/port.rs. The other 6,641 files retain their exact bytes.
The original dirty status is retained in the baseline; it is not attributed
to this implementation. Historical verifiers keep their original boundaries.

The only existing production changes are the owner/scoped memory decode
methods, the scoped delegate for the existing concrete-memory clear operation,
and native AL inversion preservation. The last is a one-arm correction
discovered by nineteen frozen cases; [scope-adjustment.json](scope-adjustment.json)
records its pinned source citation and original hash. No original C++ source,
oracle, prior recording, generated binding or historical proof is changed.

The new reference is byte-identical to the frozen planning adapter except
for its observer DLL path. [recording.json](recording.json) pins all 3,773
recorded cases, source pins and the recorded manifest; every frozen planning
observation remains present. Production edits followed recording. The new
manifest only adds source-size accounting for the native fixture and its
reused serializers. Its pre-accounting manifest is archived separately.
[generated.json](generated.json) pins immutable generated wrappers and shadow.
Runtime `.rust-anything` cache state is not treated as generated bindings.

Cargo adds only `ferriton-memory-disassembly`, a verification package using
already present dependencies. The production normal dependency tree remains
free of Python/PyO3 and observers. No lockfile dependency upgrade, native
dependency replacement, unsafe code, original-source activation, known-diff
waiver or float-tolerance change is made.

The native copied Instruction Thumb field is uninitialized and unqueried.
All other defined fields remain exact; safe Rust follows existing copied
Thumb=false semantics. Capacity uses the explicitly approved safe Rust
diagnostic rather than claiming native allocator-message equivalence.
These are documented boundaries, not edits to recorded behavior.

[validation.json](validation.json) records fresh gate/diff/shadow, complete
defined native repetitions, retained replays, workspace checks, benchmark,
map and file fingerprints. [implementation.patch](implementation.patch)
captures existing production/manifest changes against their before-images.
This receipt proves the finite checkpoint's preservation, not universal
opcode, allocation, ownership-lifetime or whole-library equivalence.
