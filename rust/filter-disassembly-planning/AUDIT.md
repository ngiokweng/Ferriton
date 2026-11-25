# Mutable-filter planning preservation audit

The entry boundary was sealed before map claims or document edits. Its
[baseline](baseline.json) fingerprints 7,180 existing non-ignored files and
records the initial dirty git status. Three allowed tracking-document edits
have exact before-images under `before/rust/`: MAP.md, HANDOFF.md and
DECISIONS.md. All other 7,177 entry files retain their bytes, including the
prior uncommitted production/Cargo changes, previous cases/generated bindings,
source/dependency locks and historical verifier evidence.

New artifacts are scoped to this planning directory,
`rust/filter-disassembly-plan.md` and
`rust/research/filter-disassembly-contracts.md`. No Rust production code,
Cargo manifest/lockfile, reference adapter or verification crate is added
or changed by this planning checkpoint. The native fixture is verification
transport, linked to the existing pinned native dependencies.

`verify.py` checks the original C++ commit/worktree and source hashes, native
Triton/Capstone DLLs, audited rust-anything executable, new observer DLL,
fixture source hashes, retained serializers and retained Python checker.
Frozen observations/inputs contain full output and reject changed bytes.
The map-pin check uses existing ADR-107 mirrors without modifying historical
receipts: 56 retained adapters and 106,090 cases, no changed source pin.
It does not claim a fresh replay of those retained Rust ports.

`validation.json` seals the new native evidence, analyzer, measured map,
documentation fingerprints and preservation result. Previous Rust diffs,
gates, tests, builds and benchmarks remain historical ADR-107 evidence;
they are not repeated for unchanged production/Cargo bytes. The new unit
has no Rust gate, benchmark, shadow, tolerance, waiver or activation claim.

Reproduction uses isolated Python 3.14.6 and separate build/DLL-loaded
processes as specified in the plan. A native/tool rebuild needs a separately
audited artifact rather than replacing frozen evidence or resealing any
historical verifier boundary.
