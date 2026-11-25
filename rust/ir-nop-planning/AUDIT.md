# IR/NOP planning preservation audit

The immutable entry baseline fingerprints 7,325 pre-existing nonignored files
from the dirty workspace. It preserves exact before-images for MAP.md,
HANDOFF.md and DECISIONS.md, the only pre-existing files changed by this unit.
The other 7,322 retain their exact entry bytes, including production Rust,
Cargo manifests/lockfile, old recordings, generated bindings, retained source
pins, historical verifiers, receipts and prior uncommitted work.

New files are confined to ir-nop-planning, ir-nop-plan.md and the primary-source
research note. The native observer is compiled in its own native-build and
links the retained pinned triton/capstone DLLs. Original C++ is clean at commit
0ff0315021c416995e169334b25eb84f818caaeb. Original source locks, prior source
inventory, native DLLs and the audited rust-anything executable are rechecked.
The complete initialized-instruction serializer is reused without modification.

The native matrix compares 2,780 complete direct/decomposed results and ten
further repeats, preserving 86,974 complete ordered rows/pass and 2,876 future
recording requests/results. Failed development checks did not become frozen
recordings. The verifier, native fixture/model/adapter and compiled observer
are sealed in source-inventory.json after the full matrix passes.

The map phase checks the existing ADR-109 mirrors afresh: 57 adapters,
109,808 recorded cases, no remaining adapter seam and no upstream source-pin
change. This does not claim a fresh replay of those Rust cases or completion
of the original C++ API. No new Rust bridge, gate, diff, benchmark, shadow,
activation, float tolerance or known-difference exception is introduced.

validation.json seals the plan/research/tracking documents and this audit.
Reproduction validates evidence bytes; do not reseal historical receipts or
substitute a rebuilt DLL/tool under an existing fingerprint. Compile before
starting DLL-loaded verification, in a separate process.
