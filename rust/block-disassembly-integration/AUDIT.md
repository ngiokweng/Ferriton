# Context in-place block-disassembly implementation preservation

The user approved ADR-104's concrete unit and explicit boundaries. The entry
workspace already contained uncommitted ADR-101/ADR-103 production, Cargo,
recordings and evidence, plus completed ADR-104 planning. Nothing was reset
or staged. `baseline.json` fingerprints 6,922 initial files reported by
`git ls-files --cached --others --exclude-standard`, excluding this new
integration directory. Seven allowed files retain exact before-images;
the other 6,915 files remain byte-identical in place.

The seven allowed files are root Cargo.toml/Cargo.lock, the shared Context
implementation, map, handoff, decisions and glossary. Cargo adds only the
new verification package and workspace membership, reusing current crates.
The production normal-dependency tree remains binding-free. New direct
tests and verification files were absent from the entry baseline.

`recording.json` archives all 1,688 cases before production edits, including
every one of 1,477 frozen native planning inputs. It records the entry
Context source fingerprint and immutable native reference/generated binding
hashes. The original bridge manifest retains its exact before-image;
only the new manifest's explicit size_sources extension is allowed.
No case, tolerance, known difference or source activation is changed.

`verify.py preserve` checks every original entry file, recording and
generated binding boundary, the original pinned commit and clean native
source tree, source-lock and accumulated source fingerprints, the frozen
observer/fixtures, native Triton/Capstone DLLs and audited rust-anything
executable. Historical verifiers are reused in memory under this new
boundary, retaining their source bytes and original historical boundaries.
The retained map uses separate copies and recovers recording line endings
there, without changing original source-hash receipts.

The actual first successful gate stdout is retained as gate.json; no check
output is reconstructed. The observed tool-persisted exact diff and source
fingerprints are archived by snapshot.py. Initial verification may reuse
these results only when all compiled-source fingerprints match. Ordinary
reproduction runs fresh build/diff/gate. Generated shadow bytes are added
to the immutable generated-file receipt after tool generation. Runtime
.rust-anything cache artifacts remain separate from those generated files.

The frozen native observer initializes live slot Thumb after vector growth
and performs no later copy/reallocation of queried slots. The port similarly
uses existing live values; separate slot-thumb rows preserve defined flags.
No native uninitialized copied Thumb or oversized-buffer read is queried.
The full native outer-loop decomposition shares its CPU decoder with the
block overload; decoded fields, late errors and hidden IT effects remain
complete regression evidence. Python independently checks bounded outer-loop
invariants; direct Rust tests establish the approved safe size boundary.
There is no projection, normalization, waiver or independent-decoder claim.

Compilation and DLL-loaded verification run in separate processes. Scenario
benchmarking runs after replay finishes, with fixture setup, JSON,
observations and bridge costs included. It establishes no direct-method or
application speed. No same-suspended-block mutation, active lifecycle/donor
routing, arbitrary opcode/graph-lifetime, allocator-exhaustion, memory filter/
control-flow-stop overload, ARM execution/IR, solver or LLVM claim is made.
