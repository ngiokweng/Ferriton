# Callback-aware instruction register allocation

Claim `codex-register-allocation-plan-2026-11-23` prepares ADR-068 after
ADR-067. This is a concrete single-unit planning checkpoint. Review and
approve this scope before bridge generation or production implementation.

## Proposed unit

Route the REGISTER allocation inside `ArmContext::create_register_expression`
through ADR-067's existing callback-safe allocator. Cover its scoped
`CallbackContext` API and the existing register arm of `create_expression`
(native OperandWrapper dispatch). Reuse the AST graph, weak registry,
reservation/publication stages, CPU write continuation and live-ID instruction
attachment. No production dependency or new production crate is needed.

Keep standalone callback-free registry helpers and seeding APIs unchanged.
Register symbolization requires separate planning because its variable IDs,
concrete reads and variable-value publication precede expression callbacks.
Memory, array, aligned and concretization allocation, arbitrary callback-list
or Context lifecycle mutation, BasicBlock simplification, segment arithmetic,
ARM execution/IR, solver and LLVM remain subsequent work.

## Analysis and port order

The frozen [rust-anything analysis](register-allocation-planning/analysis.json)
has one package, `adapter` (order 1), and one ready wave-0 unit,
`register_allocation.py`; it is the sole `start_here` candidate and uses PyO3.
There are no kept/blocked adapter units or external dependencies with missing
or unknown Rust fits. This adapter classification does not remove the
subsequent production work listed above. The production implementation reuses
existing verified crates; the native library remains the verification oracle.

Read the analyzer's risk sites in
`register-allocation-planning/adapter/register_allocation.py:30-39` before
writing the bridge port. Its string-index warnings concern enum tuple lookup,
not character offsets: preserve exact decoded selector strings. Its unordered
iteration warning concerns a key-set equality check; key order must not affect
acceptance. Preserve Python's strict integer-versus-boolean/float validation,
malformed-JSON handling, UTF-8 decoding and the distinction between transport
rejections and native errors. The 70 explicit transport cases cover these
bounded request rules. Native callback/ownership hazards are documented in
the source-derived research below.

## Source-derived contract and implementation order

Read [the primary-source research](research/register-allocation-contracts.md)
before implementation. It cites the pinned native source and current Rust
borrow boundaries. The implementation should:

1. Copy the frozen adapter to a new verification reference, changing only
   its DLL location. Analyze/bridge that unit and record all 1,150 frozen
   inputs before production edits. Retain the native observer and recordings.
2. Keep the initial attachment counter snapshot before register insertion,
   including implicit-read callback allocations. Preserve canonical parent
   metadata, flag classification, native custom byte/word placement and
   zero-extension on assignment.
3. Replace the callback-free REGISTER allocation with
   `new_expression_with_callbacks(Some(&root), 1, comment)`. This also covers
   optimization-extension auxiliaries. Reserve before symbolic callbacks,
   publish after success, and retain consumed IDs and successful nested state
   after failures. Release all CPU, registry, AST, instruction and callback-list
   borrows before invoking user code.
4. Reacquire canonical assignment metadata after callbacks. Validate the final
   width, install type/origin and mutable register ownership, then run the
   existing raw-write continuation. Write callbacks see the installed owner
   and old physical value. The physical write uses the value captured before
   callbacks even when the callback changes the owner's AST. Immutable parents
   acquire expression metadata but skip owner installation and raw writes.
5. Record the original operand/input owner only after successful assignment
   and raw write. Sweep currently live IDs in ascending order, retaining
   nested duplicate attachments, weak-owner expiry and current instruction
   metadata. Return the actual vector tail, including a later nested owner.
6. Add typed Rust tests for the cross-feature risks, run exact diff, benchmark,
   four shadow modes and gate, then replay all retained adapters. Supplement
   the frozen matrix with focused Rust/native witnesses for replacement or
   removal of an existing owner, caller-held borrow conflicts and suppressed
   concrete callback recovery where needed. Stop after this single unit.

## Frozen native evidence

[Validation](register-allocation-planning/validation.json) and
[native results](register-allocation-planning/native-results.json) contain the
reproducible measurements. The observer uses source pin
`0ff0315021c416995e169334b25eb84f818caaeb` and the retained Python 3.14.6/native
binary identities. Source hashes, observer binary and fixture hashes are
frozen separately.

The matrix contains 1,080 scenarios: both ARM architectures; direct and wrapper
calls; parent, subregister, byte and flag destinations plus AArch64 immutable
registers; both optimization and prior-instruction-owner states; and 15 modes.
Modes cover root replacement, nested volatile/register creation, symbolic
failure/null/wrong-width results, metadata changes, concrete read/write failure,
expired nested owners, write-time allocation/AST mutation and read-time nested
allocation/failure. Four valid JSON variants and 66 malformed requests bring
the frozen input count to 1,150.

Each scenario has a baseline observation plus ten deterministic comparisons.
The finite model checks 32,876 explicit assertions across 22,968 observation
rows per pass. All 540 direct/wrapper pairs agree. The model independently
derives ID consumption, physical and symbolic state, partial failure, exact
input identity, attachment membership/order, actual-tail return and selected
metadata/visibility invariants. Intermediate AST traversal rows and other
unchecked fields remain native regression evidence. This is not a complete
public API equivalence proof.

ADR-029's existing pointer-order boundary applies only to equivalent-register
written-effect keys: sort their members by original-node identity rather than
allocator address. Values and membership remain checked. No known-difference
waiver, changed historical expectation or float tolerance is introduced.

## Preservation and verification

The initial 3,634-file dirty workspace is preserved through 3,631 unchanged
files and three exact documentation before-images. Production Rust,
manifests/lockfile, all earlier plans, observers, generated bindings,
recordings and verifiers remain unchanged. All 39 source-lock entries and the
native checkout/binary identities are checked. Historical verifiers retain
their original preservation boundaries.

The new verifier rebuilds and freshly replays all 36 retained adapters and
44,431 cases in native code and Rust. The isolated measured map checks their
recording source pins without rewriting manifests or recordings; its
provenance identifies source copies and any recovered historical line endings.
Workspace formatting, locked offline all-target check, warnings-denied Clippy,
666 tests and release compilation are checked separately. These validate the
retained implementation; this planning checkpoint claims no new Rust diff,
gate, benchmark or source activation.

Reproduce from the repository root:

```powershell
python rust/register-allocation-planning/build.py
$registerPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$registerPythonRoot;$env:PATH"
python rust/register-allocation-planning/verify.py
```

Phases are `native`, `workspace`, `retained`, `map` and `report`. Keep builds
and DLL-loading phases in separate processes. Evidence is written once;
subsequent runs reject changes. The final report hashes the plan, research,
current handoff/map/decisions and all new evidence sources.

## Approval checkpoint

Approve this unit before bridge generation and production edits. Native
allocation failure, ID wraparound, optimized null dereferences, inconsistent
private state, cyclic graphs, unbounded callback recursion and an empty final
native instruction vector remain outside the defined-behavior corpus. Rust's
existing explicit borrow and empty-tail errors remain documented.
