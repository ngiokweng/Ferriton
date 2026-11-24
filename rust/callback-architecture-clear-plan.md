# Callback-scoped physical architecture clearing

ADR-090 proposes one bounded unit after completed ADR-089, claim
`codex-callback-architecture-clear-plan-2026-11-24` (planning complete).
Add `CallbackContext::clear_architecture(&mut self) -> Result<(), String>`
as a delegate to the existing owning method. Document owning and scoped
methods. Reuse the existing CPU clear, engines, stores, cursor rules and
suppression. [Primary-source contracts](research/callback-architecture-clear-contracts.md).

## Concrete contract

Native `Context::clearArchitecture` checks configured architecture, then
clears the existing CPU's physical memory/register storage. It preserves
the CPU and engine owners, modes, AST context, selected symbolic owners and
their values, counters, taint, callback entries/captures and suppression.
Both ARM targets retain exclusive tags; ARM32 retains Thumb and IT decoder
state. No symbolic concretization belongs inside clear itself.

All five callback kinds can call this narrow operation without erasing a
callback anchor or replacing an active CPU/engine. A successful concrete
read then obtains cleared physical storage. A pending write commits its
requested value after callback success and performs the existing Context
concretization. A later callback exception leaves the clear committed but
prevents that pending write. Existing concrete suppression remains sticky
on failure; symbolic exceptions/null retain their original error order.
Later callbacks still execute on success. Same-kind concrete nesting remains
suppressed, cross-kind nesting remains available and symbolic nesting must
be bounded by the caller.

Memory callbacks with a LEA still refresh after each successful callback
and before suppression resets. The native header defaults `force=true`:
refresh replaces both the LEA AST and numeric address, including a nonzero
address (the fixture observes 27 becoming 4). A callback exception skips
refresh. A register callback error during refresh propagates before the
next memory callback; clear is not rolled back. The unconfigured scoped
entry returns the exact owning error without touching state.

This physical-clear contract has native active-callback evidence. It does
not depend on ADR-089's separately approved Rust-only policy for erasing
callback registrations. Reset, architecture reselection and concrete CPU
replacement retain their separate owner/lifetime questions.

## Native evidence and analyzer order

The new [observer and source-derived model](callback-architecture-clear-planning/)
freeze 480 native scenarios, each repeated ten times: 4,800 deterministic
comparisons, 11,346 complete event/state rows and 92,184 row fields per pass.
Six valid JSON variants and 112 malformed inputs produce 598 frozen future
bridge inputs. Expected rows are derived from the native source rules;
the Rust implementation is never an oracle.

The matrix covers ARM32/AArch64, unconfigured symbolic dispatch, all five
kinds, two registrations with duplicate public IDs, clear in either slot,
one/two clears, success/throw/symbolic null, same/cross-kind nesting and retry.
Actual LEA operands cover callback failure before refresh and injected
register callback failure during successful callback refresh. The fixture's
one-shot register failure remains armed if a preceding memory callback
throws; a later direct register read can encounter that same fixture error.
Snapshots query physical values, retained seed expression IDs/evaluations,
AST identity/held value, modes, taint, counters, Thumb, exclusive tags and
all finite capture weak probes. Temporary observation engine copies die
before later callbacks. Tag/Thumb snapshots use the original CPU APIs;
the new public Rust facade does not add those unrelated APIs.

The native `exclusive` snapshot is an additional native-only ownership probe:
ArmContext currently exposes no exclusive-tag setup/query. The approved
future reference must explicitly project that field out before unit recording,
while retaining every unprojected native observation here. The Rust bridge
must not invent a tag value. Separate direct tests of the existing ARM CPU
cores can check their tag survival; those do not claim to query tagged state
through ArmContext. All other snapshot fields remain in the unit diff.

Only the default mode setting, scalar accesses, concrete LEA base and
propagated unconfigured errors are newly measured. IT survival is established
by the unchanged clear source, without a new decoder witness. Caught
unconfigured errors inside callbacks, per-byte area clear, symbolic LEA
bases, clearing from a LEA register callback, arbitrary replacement nodes,
destructor order/reentry, full AST/registry/path ownership and disabled/
ARRAY/ALIGNED branches remain outside this new native matrix. Preserve their
previous evidence and do not infer complete API or application equivalence.

`rust-anything analyze` selects `callback_architecture_clear.py` first:
one adapter package, wave 0, PyO3 bridge, ready, readiness 84. There are
no `keep`/`blocked` units or external dependencies/unknown crate fits in
this verification seam. UI and unrelated original tooling stay outside the
accepted ARM library slice. Solver/LLVM dependencies and CPU replacement
remain separate decisions in the wider migration.

Analyzer risks at `adapter/callback_architecture_clear.py:27,29,31,34`
were inspected: schema keys are compared as a set, never emitted in set
order; `.index` indexes fixed tuples rather than string code units; integer
fields require exact Python `int`, excluding bool/float, before checked
unsigned ranges. Preserve duplicate/escaped JSON keys and overwritten
nonfinite tokens exactly. There is no regex. Parsing may use Python stdlib
JSON through the existing verification-only PyO3 bridge; production remains
binding-free and never imports an adapter or native observer.

## Implementation after approval

1. Create a new reference from the frozen adapter, relocating its DLL path
   and explicitly projecting only the native-only `exclusive` snapshot field
   out of valid row objects. Use stdlib JSON for that verification-only
   projection; preserve every remaining row/key and malformed-request result.
   Analyze/bridge this single unit and record all 598 frozen inputs before
   production changes. Check those recordings against the same projection
   of the frozen observations. Keep the original observer/model/inputs/
   unprojected observations and source inventory byte for byte. Add real test
   calls to recording when applicable; retain generated edge cases too.
2. Add the scoped delegate and concise owning/scoped docs describing purpose,
   unit success/error return, pending access order and preserved engine state.
   Do not replace CPU state, change clear algorithms, reset suppression or
   add a dependency, unsafe code, traversal cap or new callback policy.
3. Write verification behavior only in `src/port.rs`; generated bindings
   and wrappers remain tool-owned. Run refresh if signatures change. Use the
   real owning Rust Context and scoped method, never the Python model/native
   observer as runtime implementation.
4. Add binding-free Rust tests for both CPUs, all kinds/slots, pending read/
   write success/failure, repeated clear, nested same/cross-kind visibility,
   old AST/seed state, Thumb and unconfigured symbolic errors. Include actual
   mutable/immutable memory facades and LEA callback/refresh error order.
   The production facade need not expose exclusive/decoder APIs; check tag
   survival separately through both real CPU cores and preserve retained CPU
   tests. Never return a synthetic tag constant from the Context bridge.
5. Build, require an exact diff on every recorded case, benchmark with bridge
   costs reported as fixture costs, generate/replay four shadow modes and
   pass the source-aware 12-check gate. No known-difference/tolerance waiver
   or edited recording. Rebuild/replay all 47 retained adapters, run locked
   offline workspace checks and regenerate an isolated measured map. Stop
   after this one implementation unit, reporting gate/diff/bench/risks.

## Preserved checkpoint and reproduction

All 47 existing adapters freshly match 83,945 native/Rust cases with unchanged
recording source pins. Workspace fmt, all-target locked offline check,
warnings-denied Clippy, 780 tests and release build pass.
[Validation](callback-architecture-clear-planning/validation.json) |
[Measured adapter map](callback-architecture-clear-planning/PORT_MAP.md).
No new Rust bridge, gate, diff, benchmark or activation is claimed at this
planning checkpoint. The adapter map measures existing verification units,
not completion of the whole ARM library.

The initial 5,591-file workspace boundary is preserved: 5,588 files remain
in place and three documentation files have exact before-images. Production
Rust, Cargo manifests/lock, prior plans, recordings, generated files and
historical proofs retain their bytes. Source locks, researched sources,
pinned checkout, native/observer DLLs and source-aware gate tool are checked.
Historical verifiers retain their own boundaries; do not reseal them.

```powershell
$physicalClearPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$physicalClearPythonRoot;$env:PATH"
python rust/callback-architecture-clear-planning/build.py
python rust/callback-architecture-clear-planning/verify.py
```

Verification phases: native, workspace, retained, map, report. Keep builds
and DLL-loaded checks in separate processes. Stop for approval of this
concrete plan and its one scoped delegate before bridge generation or
production edits, as required by rust-anything. Context reset/reselection,
CPU-state replacement, BasicBlock simplification, segment arithmetic,
ARM execution/IR, solver and LLVM remain separate. Load rust-anything next.
