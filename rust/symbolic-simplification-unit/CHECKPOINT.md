# Direct AST simplification and symbolic callback dispatch

Claim `codex-symbolic-simplification-2026-11-23` implements the approved
[ADR-064 plan](../symbolic-simplification-plan.md) under ADR-065. The production
API extends the existing binding-free AST core and ARM Context; the PyO3 crate
is a separate characterization bridge.

`simplify_ast_with` implements the native FIFO worklist. Callback output feeds
the next callback and the returned root becomes the walk root. Child slots are
read in current index order without holding node borrows across callbacks.
Shared owners are visited by edge occurrence without deduplication, metadata
children are skipped by width, logical children are visited and Reference
expression bodies are not implicitly unrolled. The root itself is not filtered
by width.

Child replacements reuse `NodeHandle::set_child`, including native parent/cache
updates and failure timing. Earlier mutations survive later callback or width
errors. Replacement compatibility is checked after installing the returned
owner, followed by the native conditional parent initialization. Retained old
owners remain separately observable.

`ArmContext` adds `CallbackKind::SymbolicSimplification`, ordered AST-returning
callbacks, direct `simplify` and root-only `process_ast_callbacks`. The scoped
`CallbackContext` exposes both calls and an AST-context getter. No graph, CPU,
registry, instruction or callback-list borrow crosses user code. Symbolic
callbacks have no concrete-kind suppression flag; bounded nested operations
and calls after errors run again. Duplicate identity removal remains first
match, and clear covers all five callback lists.

The explicit dispatcher represents optional input/output owners and requires
no configured architecture. Its wrong-kind guard depends on the existence of
any callback kind. Direct Context simplify instead checks symbolic state before
nonnull-root validation. A callback's null return is rejected immediately,
while an unprocessed null input can pass through explicit dispatch.

The callback-free registry's direct `simplify` shares the nonnull/no-callback
path. Existing expression construction remains explicitly callback-free and
direct simplification does not consume expression IDs. Automatic allocation
hooks, with their reserved IDs and staged publication, are a later unit.

All 765 recorded cases match exactly, including every one of the 554 frozen
inputs. The new gate passes 12/12, and old, shadow, new and per-unit original
override modes each reproduce all cases with zero mismatches. The unchanged
native observer repeats 400 scenarios ten times. Its finite DAG model checks
33,678 explicit invariants/modeled fields per pass, with 7,414 non-printer
observation rows and 1,014 exact three-representation printer rows. Only the
model's asserted fields are independently computed; cache hashes, levels,
parent counts and other unchecked observations remain native regression
evidence.

Eleven new binding-free integration tests and two bridge tests bring the
workspace to 660 passing tests. They cover both real ARM CPUs, callback chain
ownership and management, null/engine precedence, partial failures, concrete
callbacks entering nested symbolic operations, reference/array boundaries,
external-parent propagation and a 20,000-level walk/release on a 256 KiB thread
stack. Workspace format, locked offline all-target check, Clippy with warnings
denied, debug builds and release compilation pass.

All 34 retained adapters freshly replay all 43,341 cases against native and
rebuilt Rust, and each retained gate passes 12/12. Retained gate details and
the current measured 35-adapter, 44,106-case map are recorded in the
[validation receipt](validation.json) and
[measured map](../symbolic-simplification-integration/PORT_MAP.md).
The [bridge-inclusive benchmark](../symbolic-simplification-integration/bench.json)
and [tool verdict](../symbolic-simplification-integration/bench.txt) report
133.80 us native versus 44.48 us Rust per scenario, 3.01x. Tool verdict: Ship it:
every function is faster in Rust, call included. This measures serialized
fixture calls, including context setup, transport, printing and the bridge.
It does not measure ARM execution or whole-application speed.

The [preservation audit](../symbolic-simplification-integration/AUDIT.md)
checks 2,734 prior files and nine exact before-images from the initial 2,743-file
boundary. All 39 source-lock entries, earlier recordings, planning evidence,
generated wrappers and existing dirty work remain preserved. The ninth archived
file is a retained concrete-only helper needing two exhaustive-match arms for
the new enum variant; its accepted request domain and recordings are unchanged.
Downstream exhaustive Rust matches over `CallbackKind` also need the new arm.
Only this verification bridge is added to the workspace/lockfile. No production
dependency, alternate evaluator, unsafe code or known-difference waiver is added.

Reproduce from the repository root using the retained isolated Python runtime:

```powershell
$simplificationPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$simplificationPythonRoot;$env:PATH"
python rust/symbolic-simplification-unit/verify.py
```

Phases are `workspace`, `retained`, `unit`, `gates`, `bench` and `report`. Each
uses this implementation's preservation boundary and runs in a separate
process. Build before loading Windows DLLs. The verifier uses the already
audited scoped gate executable, checks its fingerprint and preserves every
older verifier's historical boundary.

Stop after this implementation checkpoint. No source activation or next unit
is performed. Arbitrary callback-driven graph edits beyond returned
replacements, callback-list/lifecycle mutation during dispatch, automatic
allocation hooks, BasicBlock simplification, segment arithmetic, ARM execution/IR,
solver and LLVM remain separate. Native undefined behavior and ADR-029's
allocator-dependent pointer-order boundary retain their existing exclusions.
Finite witnesses do not prove complete public API equivalence.
