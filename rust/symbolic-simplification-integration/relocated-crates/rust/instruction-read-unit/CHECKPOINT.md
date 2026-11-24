# Instruction-aware ARM operand AST reads

ADR-059 completes the user-approved ADR-058 unit, claim
`codex-instruction-read-2026-11-23` (2026-11-23).
[Validation](validation.json) | [Preservation audit](../instruction-read-integration/AUDIT.md) |
[Approved plan](../instruction-read-plan.md) |
[Primary-source research](../research/instruction-read-contracts.md).

The existing binding-free `SymbolicRegistry`, `ArmContext` and scoped
`CallbackContext` now provide direct operand/memory AST reads and explicit
`*_ast_for_instruction` overload equivalents. Completed register/immediate
reads append original operand metadata and the exact returned handle. Memory
reads publish their load before valid segment, base and index inputs, in
that order, retaining earlier effects when a later read fails. Extra count
and carry reads dispatch callbacks without becoming independent inputs.

`memory_ast_from_value` separates pre-callback address/size, refreshed operand
and LEA, and the already-read concrete value. Context dispatches callbacks and
reads physical memory exactly once before borrowing the registry. Old-address
symbolic-byte/aligned owners can therefore coexist with refreshed physical
bytes, while arrays follow the current LEA. Mutable memory and wrapper paths
expose refresh even on errors. A read does not initialize a missing LEA.
Refresh failures publish no load and retain both kinds of read suppression.
Implicit reads skip foreign architecture IDs using real CPU metadata.

All graph construction, decorators, modes, node ownership and effect sets
reuse their existing implementations. Thin Context forwards expose existing
registry snapshots, callback-free expression seeding and memory-variable
physical synchronization; `ExpressionHandle::ptr_eq` observes exact ownership.
No new production crate, dependency, evaluator or unsafe ownership is added.
Generated PyO3 code remains separate from the production cores.

## Evidence

The new adapter matches **1,514/1,514** exact cases recorded before production
edits, including all **1,303** frozen planned inputs. The two unchanged native
observers again check **1,124** scenarios ten times identically. Independent
models recompute **6,263** semantic rows per pass and retain **3,366** exact
printer rows across three representations. Four shadow modes each match
all 1,514 calls with zero mismatches. No known difference or tolerance is used.

The new gate and all **31 retained gates** pass **12/12**. All **38,965**
retained cases freshly match in both native code and Rust. Workspace format,
locked offline all-target check, Clippy with warnings denied, **623 tests**,
debug-module builds and release compilation pass. Seven new typed core tests
exercise both actual ARM CPUs; two adapter tests check transport and failure
observations. The [measured map](../instruction-read-integration/PORT_MAP.md)
contains 32 adapter ports and 40,479 recorded cases. This is adapter coverage,
not complete public API or instruction-execution coverage.

The bridge-inclusive fixture benchmark measures **203.48 us native** versus
**76.70 us Rust**, **2.65x**, with the verdict to ship. It includes request
parsing, fixture setup, graph construction, observation printing and the Python
bridge over the whole recording. It does not time ARM instruction execution
or isolate the typed production API's cost.

The baseline preserves **2,314** prior files and eight exact approved
before-images, including preexisting dirty work, both frozen observers, all
earlier recordings and generated wrappers, and all 39 source-lock entries.
Historical gate runs use isolated copies and preserve recorded line endings.
The [audit](../instruction-read-integration/AUDIT.md) explains the reused
scoped gate tool, size accounting, workspace lockfile and runtime fingerprints.

## Reproduction and boundary

From the repository root, use the retained isolated Python 3.14.6 runtime:

```powershell
$readPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$readPythonRoot;$env:PATH"
python rust/instruction-read-unit/verify.py
```

Parts are `workspace`, `retained`, `unit`, `gates`, `bench` and `report`.
The verifier builds before loading Windows DLLs and uses separate processes.
Old verifiers retain their historical preservation boundaries; do not rewrite
them to accept this delta. Use this new verifier for current production checks.
The implementation plan and initial/supplemental planning evidence stay frozen.

Stop at this unit's checkpoint. Source activation, segment LEA arithmetic,
instruction execution/IR, expression-creation/write-effect overloads, other
symbolic callbacks, simplification and callback-list/lifecycle mutation during
dispatch remain separate. Invalid private native wrapper tags stay outside
the typed domain. ADR-029 excludes allocator-dependent pointer tie ordering;
membership, metadata, identity deduplication and first-key ordering remain
observable. Solver and LLVM decisions remain open.
