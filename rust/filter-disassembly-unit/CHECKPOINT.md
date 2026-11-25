# Mutable-filter memory disassembly checkpoint

ADR-109 completes the approved ADR-108 mutable-filter memory disassembly
unit (2026-11-25), claim `codex-filter-disassembly-2026-11-25` (done).

[Approved plan](../filter-disassembly-plan.md) |
[Primary-source research](../research/filter-disassembly-contracts.md) |
[Validation](../filter-disassembly-integration/validation.json) |
[Preservation](../filter-disassembly-integration/AUDIT.md) |
[Measured map](../filter-disassembly-integration/PORT_MAP.md).

Owner/scoped disassemble_with_filter(address, Option<&mut F>) passes the
live working vector and actual scoped Context to a stateful filter. Guard
architecture before nullable-filter rejection. Fetch all sixteen captured
bytes, decode, append a clone and advance the independent wrapping cursor,
then invoke filter: true stops, false continues regardless control flow.
Vector edits including zero/full-u32 sizes never change the advanced cursor.
Final block construction copies again without rebasing labels. Both clone
stages follow ADR-029 false Thumb; copied native Thumb is never read.
Top-level working/final-vector reservations use the approved Rust capacity
diagnostic, with no count cap or native exhaustion claim. Errors return no
partial block but retain Context/filter/IT state. Direct filter errors do
not suppress callbacks; errors escaping an ordinary entry leave that kind
sticky, while caught errors allow normal cleanup. Separate nested filtered
calls use the same actual CPU without unsafe or production dependencies.

All 3,718 recorded cases match, including all 3,507 frozen inputs. Gate
passes 12/12, four shadow modes have zero mismatches, 20 binding-free tests,
three bridge tests and 24 extra transport traps pass. The unchanged native
matrix rechecks 3,423 complete compositions and ten further repeats (34,230
comparisons), retaining 155,597 ordered rows and 341,871 Python assertions/pass.
Python independently models full vector/cursor/polarity/error/live-state
and suppression rules, including 16/0 outer-fetch callbacks per successful
filter. Captured-byte/address checks additionally cover filter3/routes0-2.
Both native paths share decoder/filter/serializers; general buffers, late
incomplete failures and nested decoder/IT outputs remain regression data.

All 56 retained adapters freshly match 106,090 native/Rust cases. The
measured map has 57 adapters/109,808 cases and unchanged recording pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
938 tests and debug/release builds pass.

Isolated scenario timing is 394.606 us native
versus 285.517 us Rust (1.38x),
including fixture setup, JSON, observations and bridge. No direct API or
application-speed improvement is inferred.
Benchmark verdict: Ship it: every function is faster in Rust, call included.

The 7,206-file dirty entry boundary retains 7,199 unchanged in-place files
and seven exact before-images. Cargo adds only the verification package;
production stays binding-free with unchanged dependencies. Frozen planning,
prior cases/generated bindings, original C++, source/dependency pins and
historical verifier boundaries retain bytes. No tolerance, waiver or source
activation occurs. An initial recording under the wrong system Python was
rejected and archived as diagnostics; the accepted isolated-Python recording
was sealed before production edits and remains unchanged.

```powershell
$filterDecodePythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$filterDecodePythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$filterDecodePythonRoot/python.exe"
& "$filterDecodePythonRoot/python.exe" rust/filter-disassembly-unit/verify.py
```

Use filter-disassembly-unit/verify.py with isolated Python 3.14.6 as in
the checkpoint. Phases are workspace, retained, unit, bench and report.
Keep compilation and DLL-loaded verification separate. Ordinary reproduction
runs fresh build/diff/gate. Native/tool rebuilds need separately audited
artifacts; do not reseal old verifiers or receipts.

Gate scans the catching adapter; native core/filter errors are also reached
by frozen cases and direct tests. Locked offline workspace checks validate
the root Cargo.lock despite the unit-local gate warning. Rust raw Vec edits
keep approved move/allocation behavior; exact native capacities/undefined
Thumb and arbitrary graph/destructor lifetimes are outside this comparison.

Stop at this completed approved unit; no next-unit work has started.
Suspended-vector/same-active-filter aliases, active CPU lifecycle/donor
routing, arbitrary registered-callback opcode/LEA/size edits, full graph/
destructor lifetimes, arbitrary opcodes, ARM execution/IR, solver and LLVM
remain separate. Load rust-anything next; whole-library migration is incomplete.
