# Callback-aware instruction register allocation

ADR-069 implements the user-approved [ADR-068 plan](../register-allocation-plan.md),
claim `codex-register-allocation-2026-11-23`.
[Validation](../register-allocation-integration/validation.json) |
[Preservation audit](../register-allocation-integration/AUDIT.md) |
[Measured map](../register-allocation-integration/PORT_MAP.md).

`ArmContext::create_register_expression` now uses the existing staged allocator
for the REGISTER owner and optimization-extension auxiliaries. The existing
scoped callback API and OperandWrapper register route share this behavior.
The initial attachment ID stays before insertion's implicit reads. IDs are
reserved before symbolic callbacks and published only after success; nested
state and consumed IDs survive failures. Canonical assignment metadata is
reacquired after callbacks without holding registry, graph, CPU or instruction
borrows across user code.

The insertion temporary is explicitly released before assignment. Differential
testing found that otherwise a discarded extension root retained auxiliary
owners through write callbacks, causing four extra-attachment mismatches.
The native temporary expires before assignment. Releasing the Rust handle
restores the observed weak-owner lifetime without changing the recordings.

Mutable register assignment still installs the owner before raw-write
callbacks, captures the physical value before callbacks, and writes that
captured value afterward. Immutable parents skip owner installation and raw
writes. Written effects keep the original operand and input owner. Live-ID
attachment retains nested duplicates, callback-updated metadata and the actual
final vector tail, including owners created by a write callback.

All 1,361 recorded cases match exactly, including all 1,150 frozen inputs.
The new source-aware rust-anything gate passes 12/12. Four shadow modes each
replay all cases with zero mismatches. The source-aware size check counts the
Python facade and native observer: 490 Rust lines versus 225 source lines,
2.2x. Generated wrappers, recordings and historical expectations are unchanged;
the new manifest adds only the established `size_sources` accounting metadata.

All 36 retained adapters freshly match 44,431 native/Rust cases. The measured
map contains 37 adapters and 45,792 recorded cases with unchanged source pins.
Workspace format, locked offline all-target check, Clippy with warnings denied,
676 tests, debug compilation and release compilation pass. Eight new
binding-free tests and two bridge tests cover ownership, nested attachments,
partial failures, exact input identity and strict transport token rules.

The unchanged source-pinned observer repeats 1,080 scenarios ten times; its
finite model checks 32,876 explicit assertions across 22,968 observation rows
per pass. Intermediate AST walks and unchecked fields remain native regression
evidence. Six supplemental native scenarios repeat ten times each and check
52 independently specified rows per pass for owner replacement/removal during
read/write callbacks. Corresponding Rust tests check the IDs, owner values,
captured writes and attachment results. Rust borrow-conflict handling is also
tested; native reference invalidation and empty-vector tail undefined behavior
are excluded. ADR-029's existing equivalent-register pointer-order boundary
remains limited to effect-member tie order, with membership and values checked.

The bridge-inclusive fixture benchmark measured 167.98 us native versus
18.53 us Rust, 9.07x. Tool verdict: "Ship it: every function is faster in Rust,
call included." This includes serialized scenario transport, context setup,
callbacks and JSON output; it does not measure ARM execution or application
speed.

The initial 3,703-file dirty boundary is preserved as 3,697 unchanged files and
six exact approved before-images. Only the Context source, root workspace
manifest/lockfile and current map/handoff/decisions change among existing
files. Cargo adds one verification package; existing dependency packages and
production dependencies are unchanged. All 39 source-lock entries, native
source/binary identities, the frozen plan, prior cases and generated bindings
remain checked. Historical verifiers retain their original boundaries.

Reproduce from the repository root:

```powershell
python rust/register-allocation-integration/build.py
$registerPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$registerPythonRoot;$env:PATH"
python rust/register-allocation-unit/verify.py
```

Phases are workspace, retained, unit, bench and report, each in a separate
process to keep loaded Windows DLLs out of subsequent builds. The gate uses
the existing fingerprinted source-aware executable; no gate check is waived.
The workspace's locked commands check the root lockfile. The final report
records source/test, documentation and evidence hashes plus the exact
implementation patch against this checkpoint's before-images.

Stop at this implementation checkpoint. No source binding was activated and
no subsequent unit was started. Callback-free registry helpers/seeding,
register symbolization, memory/array/aligned/concretization allocation,
callback-list/Context lifecycle mutation, BasicBlock simplification, segment
arithmetic, ARM execution/IR and solver/LLVM remain separate. Finite witnesses
do not establish complete public API equivalence.
