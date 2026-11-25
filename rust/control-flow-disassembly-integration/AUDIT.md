# Control-flow disassembly implementation preservation

The approved ADR-106 entry already contained uncommitted production, Cargo,
planning and verification work. `baseline.json` fingerprints 7,063 initial
files from `git ls-files --cached --others --exclude-standard`, excluding
only this new integration directory. Nothing was reset, staged or committed.

Seven explicit before-images retain the exact entry bytes of Cargo.toml,
Cargo.lock, arm-context-core/src/lib.rs and the four migration tracking
documents. The other 7,056 existing files remain identical in place,
including all frozen ADR-106 planning artifacts, previous cases/generated
bindings, source/dependency pins and historical verifier sources/evidence.
Current verification checks those bytes without resealing earlier boundaries.

The dedicated native reference differs from the frozen planning adapter only
by its relative DLL path. Bridge generation and record ran before production
edits. All 4,590 cases include the 4,379 frozen native inputs. Recording,
generated binding and original manifest byte receipts are retained separately
from the justified size_sources manifest extension and runtime tool caches.
Generated shadow receipts are added after tool generation; no original
source is activated or rebound.

Cargo adds only the new verification package and workspace membership using
existing dependencies. Production stays binding-free and adds no external
dependency or unsafe code. The approved clone(false) Thumb and fallible
one-slot-capacity boundaries are documented in ADR-106 and the checkpoint;
native undefined flags, allocator exhaustion and nontermination are not
parity probes.

The unchanged native observer compares complete ordered rows to a separate
source-derived outer loop, plus ten further repeats, preserving every
defined instruction field, callback/failure row, sparse memory, block display
and endpoint and hidden-state probe. Both native paths share the decoder.
Python captured-buffer/termination checks apply to successful outer results,
and callback counts are conditional on observed callbacks. Complete dispatch,
decoded metadata, late failures and IT outcomes remain native regression
evidence as specified in ADR-106 MODEL-REVIEW.md. No rows are projected or
normalized; no known difference or float tolerance is introduced.

Compilation and DLL-loaded phases run in separate processes. Locked offline
workspace checks validate root Cargo.lock despite the gate's unit-local
lockfile warning. Native/tool rebuilds need separately audited artifacts.
The new verifier reuses earlier replay/map mechanics in isolated modules
under this checkpoint's preservation callback, without editing their sources.
The first completed unit phase reused actual previously captured passing
diff/gate output bound to exact compiled-source fingerprints after correcting
only a copied shadow-switch name in this new verification script. Fresh native
compositions/repeats, all shadow modes and extra transport checks still ran.
Ordinary reproduction runs fresh build/diff/gate; no gate result is inferred.
