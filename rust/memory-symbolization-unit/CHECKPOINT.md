# Direct memory symbolization implementation checkpoint

ADR-073 implements the user-approved [ADR-072 plan](../memory-symbolization-plan.md),
claim `codex-memory-symbolization-2026-11-24`.
[Validation](../memory-symbolization-integration/validation.json) |
[Preservation audit](../memory-symbolization-integration/AUDIT.md) |
[Measured map](../memory-symbolization-integration/PORT_MAP.md).

## Result and scope

ArmContext and scoped CallbackContext now expose callback-aware
`symbolize_memory(&mut MemoryAccess, String)`, returning the outer variable.
The operation covers bitvector, aligned, array and combined mode settings.
It preserves pre-GET address/size snapshots, the live post-callback operand,
one captured raw write, staged expression allocation, lazy arrays,
descending byte installation, partial failures and weak AST-value lifetimes.
No instruction effects or attachment sweep are added.

The additive `on_memory_read_mut` API accepts mutable operands. Existing
`on_memory_read` callbacks retain their immutable signature and share the same
ordered list, LEA refresh and concrete-kind suppression. Short registry seams
create/update variables and install aligned, array and byte owners between
callbacks. Numeric STORE indices follow the current array's index width,
which a callback can replace. No eager assignment-width validation is added.

Callback-free seeding and registry operations remain available. The scoped
memory-value helper delegates to the existing callback-free synchronization
API; it is not a new general callback-aware variable-value setter. Shared
value validation now reports caller-held mutable variable borrows explicitly.
Production crates require no new dependencies or native observer bindings.

## Evidence

All 3,819 recorded cases match, including all 3,608 frozen planning inputs.
The source-aware gate passes 12/12. Four generated shadow modes each replay
every case with zero mismatches, including the per-unit original override.
Ten binding-free integration tests cover publication, raw-write capture,
mutable/immutable callback order, consumed IDs, suppression, partial failures,
replacement widths and dead AST values. Three verification-crate tests cover
strict transport tokens and exact output from all 288 frozen supplements.

The unchanged main native observer repeats 3,520 scenarios ten times and
checks 179,472 independently derived assertions over 195,200 rows per pass.
The two unchanged supplemental observers repeat 256 filtering/LEA scenarios
and 32 callback-array-sort scenarios ten times. Their complete rows also
match the Rust fixture in unit tests. Only the model's explicit assertions
are independently derived; other observed fields remain native regression
evidence.

All 38 retained adapters freshly replay 47,451 native/Rust cases. The measured
map has 39 adapters and 51,270 cases with unchanged recording source pins.
Workspace fmt, locked offline all-target check, warnings-denied Clippy,
703 tests, debug modules and release compilation pass.

The bridge-inclusive fixture benchmark measures 497.46 us native versus
262.98 us Rust, 1.89x. The tool verdict is: "Ship it: every function is faster
in Rust, call included." These measurements include fixture setup, callbacks,
serialized transport and output. They do not measure ARM execution or whole
application speed.

## Preservation and reproduction

The initial 4,049-file dirty boundary is preserved as 4,041 unchanged files
and eight exact approved before-images. Frozen plans, source locks,
recordings, generated wrappers, prior verifiers and native identities are
unchanged. The workspace/lockfile add only the verification package.

From the repository root, use the retained isolated runtime:

```powershell
$memoryPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$memoryPythonRoot;$env:PATH"
python rust/memory-symbolization-unit/verify.py
```

Phases are `workspace`, `retained`, `unit`, `bench` and `report`. Keep build
and Windows DLL-loading phases in separate processes. The verifier checks
the frozen source and binary identities, recording and generated-binding
hashes, exact before-images, current production/test sources and evidence.
Historical verifiers keep their original preservation boundaries.

Stop after this unit. No original source binding is activated. The memory-area
overload, other instruction/concretization allocation hooks, callback-list/
mode/Context lifecycle mutation, BasicBlock simplification, segment arithmetic,
ARM execution/IR and solver/LLVM remain separate. Native allocation failure,
ID wraparound, invalidated raw references, inconsistent private state,
unsupported forged metadata, cyclic graphs and unbounded recursion retain
the preceding exclusions. Finite witnesses do not prove complete public API
or application equivalence.
