# Instruction-associated memory creation and operand dispatch

Claim `codex-instruction-memory-write-2026-11-23` implements the user-approved
[ADR-062 plan](../instruction-memory-write-plan.md). Production extends the
existing binding-free registry, ARM Context and scoped callback view; the
generated PyO3 crate is a separate characterization bridge.

`prepare_memory_expression` shares descending byte/array construction and
aligned-cache handling across direct registry and Context calls. Creation
publishes each completed segment/base/index input and the exact original store
node before raw physical synchronization. The final original-store expression
and live-ID attachments follow successful synchronization. Wider inputs are
accepted when their evaluated values fit; late errors retain earlier effects.
Array indexes consume existing LEAs and remain live only with SYMBOLIZE_STORE.
Aligned owners and their auxiliary IDs are excluded from this call's attachment.

Context/scoped entry points use `InstructionHandle` and brief fallible borrows.
Callbacks see installed owners, published effects and old physical memory.
Source/owner mutations, nested appends, late metadata, taint and sticky failure
suppression survive. The physical write uses the pre-dispatch captured value.
OperandWrapper dispatch shares these paths and ADR-061 register creation;
immediates retain the native invalid-operand error.

The existing scalar trait could not represent safe public custom memory ranges.
`MemoryState::write_concrete_memory_operand` now carries byte size and bit width
separately; both real ARM CPUs validate the value against the operand bit width
before scalar-size validation, then write the low physical bytes. Existing
standard scalar APIs remain available. Context uses the same operand-aware
boundary. Typed tests include three-byte metadata and a 21-bit range whose
value exceeds its two physical bytes. No production crate or dependency,
alternate evaluator, registry or unsafe code was added.

The 1,641 recorded cases include all 1,430 frozen inputs and were captured
before production edits. All match exactly; gate passes 12/12 and each of four
shadow modes matches all 1,641 calls. The unchanged source-pinned observer
reproduces 1,276 scenarios ten times, with 126,198 independent invariant
assertions over 73,662 semantic rows per pass and 45,720 exact printer rows.
Only the explicit model assertions are independently derived. Printer strings
and other observed fields remain native regression evidence.

All 1,641 new cases match exactly, including all 1,430 frozen inputs.
Four shadow modes each match 1,641 calls with zero mismatches; the new and
all 33 retained gates pass 12/12. All 41,700 retained cases freshly match
native code and rebuilt Rust. The measured map contains 34 adapters and
43,341 exact cases. Workspace formatting, locked offline all-target check,
Clippy with warnings denied, 647 tests, debug modules and release build pass.

The bridge-inclusive fixture benchmark is 456.11 us native versus 200.85 us Rust, 2.27x.
It measures serialized characterization calls, transport and printing; it
does not measure ARM instruction execution or whole-application speed.
Tool verdict: Ship it: every function is faster in Rust, call included.

Current checkpoint measurements and preservation receipts are assembled in
[validation.json](validation.json) and the
[preservation audit](../instruction-memory-write-integration/AUDIT.md).

Reproduce from the repository root:

```powershell
$memoryPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$memoryPythonRoot;$env:PATH"
python rust/instruction-memory-write-unit/verify.py
```

Parts are `workspace`, `retained`, `unit`, `gates`, `bench` and `report`.
Each uses this implementation's preservation boundary. Earlier verifiers and
their historical boundaries remain unchanged. DLL-loading phases run in
separate processes and follow builds.

Stop after this unit's implementation checkpoint. Source activation,
simplification/other symbolic callbacks, callback-list/lifecycle mutation,
arbitrary external operand mutation during dispatch, segment arithmetic,
ARM execution/IR, solver and LLVM remain separate. Native undefined-behavior
exclusions and ADR-029's equivalent-key pointer-order boundary remain in force.
Caller-held instruction borrow conflicts return explicit Rust errors. Fixture
benchmarking and finite witnesses do not establish whole-application speed or
complete API equivalence.
