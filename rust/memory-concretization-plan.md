# Callback-aware memory concretization allocation

Claim `codex-memory-concretization-plan-2026-11-24` prepares ADR-078 after
the completed ADR-077 instruction memory allocation unit. This checkpoint
contains a concrete proposal and frozen native observations. Production
implementation and bridge generation follow approval of this single unit.

## Proposed unit and order

Stage the existing `ArmContext::concretize_memory` operation and its scoped
CallbackContext counterpart through callback-aware expression allocation.
Use that same byte operation in `sync_memory`, the automatic tail of
`write_memory`, `write_byte` and `write_memory_area`. Preserve their public
signatures and existing physical-write sequencing. Include both ARM targets,
bitvector/aligned/array/combined storage, lazy arrays, mutable GET operands,
LEA refresh, suppression, reentry, partial failure, counters and weak ownership.

Reuse Context's staged allocator and short registry array access/install
operations. Add an erase-only registry seam if needed; do not insert a byte
owner during concretization. No new production crate or dependency is needed.
Keep standalone callback-free registry operations and explicit seeding APIs
separate. Register concretization, concretize-all API migration, callback-list/
mode/Context lifecycle mutation, BasicBlock simplification, segment arithmetic,
ARM execution/IR, solver and LLVM remain separate units. Existing concretize-all
is used only as a callback state-mutation witness in this fixture.

The [rust-anything analysis](memory-concretization-planning/analysis.json)
contains one package, `adapter`, and one wave-0 PyO3 unit,
`memory_concretization.py`, the sole `start_here` candidate. There are no kept
or blocked adapter units and no missing/unknown dependency fit. This describes
the verification transport, not the remaining Triton library or a completed
application lift. The production operation reuses existing Rust cores.

Read the transport risk sites at
`memory-concretization-planning/adapter/memory_concretization.py:35,37,41`
and the [primary-source research](research/memory-concretization-contracts.md)
before implementation. Decoded key sets are order-independent; observation
rows remain ordered. Tuple selector lookup is not Unicode slicing. Preserve
duplicate decoded keys with Python's last value, escaped keys, strict integer
flags, malformed-JSON handling and transport/native-error distinctions.
The adapter contains no regular expressions or application text patterns.

## Native byte operation and implementation sequence

Native pin: `0ff0315021c416995e169334b25eb84f818caaeb`.
Follow the research citations in `symbolicEngine.cpp:123-150,383-425`,
`context.cpp:390-435,1039-1048`, both ARM CPUs and callback dispatch.

1. Check the engine before direct concretization. Snapshot the supplied
   range, then visit ascending original addresses with u64 wraparound on
   both targets. A non-array byte erases its owner and overlapping aligned
   entries without GET or expression allocation.
2. In array mode, dispatch GET using a temporary one-byte operand, including
   the existing LEA refresh. Read the physical byte at the original captured
   address after callbacks. Native's address overload ignores changes to
   that temporary operand's address/size. Current `sync_memory` instead uses
   an access reader and adopts those edits; introduce a private captured-
   address read seam without changing unrelated public access reads.
3. Obtain the current array only after GET succeeds. If absent, allocate a
   GPR-index-width ARRAY as VOLATILE with empty comment through the existing
   callback-aware allocator. Install its callback replacement. Outer success
   overwrites nested array changes; failure preserves nested state and IDs.
4. Build a STORE referencing that current array and the captured physical
   byte. Its numeric index follows the current array's index width, which
   may differ from GPR width. Allocate a MEMORY expression with exact comment
   `Concretization`; reserve the ID before callbacks. Preserve null/error
   failures and extension auxiliaries under AST optimization.
5. Install the returned expression as the array, set its one-byte original-
   address origin, then erase that byte owner and overlapping aligned entries.
   Do not eagerly require an array replacement. A scalar lazy replacement
   fails before STORE allocation; a scalar STORE replacement can succeed for
   this byte and fail at the next byte, after its GET. Preserve that prefix.
6. Retain the local STORE node through the byte call even when callbacks
   replace it, so its captured prior-array expression remains alive at the
   native lifetime boundary. Release CPU, registry, AST and callback-list
   borrows across user callbacks. Do not retain all prior roots indefinitely.

There is no ONLY_ON_SYMBOLIZED installation filter, implicit register-input
publication, instruction attachment/sweep or physical SET in the byte
concretizer itself. LEA refresh can still cause register callbacks. GET
suppression remains set after callback/LEA errors; symbolic callbacks have
no corresponding recursion suppression.

Automatic write tails preserve the entire physical pass before the ascending
concretization pass. A physical SET failure prevents the outer sync pass;
a sync failure retains all completed physical writes and its symbolic prefix.
Disabling outer SET callbacks does not disable GET or symbolic allocation
callbacks in synchronization. Empty area writes still check architecture.

## Frozen native evidence and limits

[Native results](memory-concretization-planning/native-results.json) contain
7,136 scenarios, each with one baseline and ten deterministic comparisons:
71,360 comparison calls. The explicit finite model checks 155,304 assertions
over 243,404 observation rows per pass. All 1,232 vector/pointer pairs agree
on complete traces. Four valid JSON variants and 110 malformed requests make
7,250 frozen future bridge inputs, with no known-difference waiver or tolerance.

The matrix covers byte/access direct concretization, byte/access writes and
vector/pointer area writes; one/four/64-byte, wrapping and empty area boundaries;
all four storage modes; prior owners and initialized/lazy arrays; AST optimization;
outer SET callbacks on/off; initial/first/middle-stage replacements; scalar,
different-index-width, null and extension roots; retained/dropped nested
allocations, nested concretization and nested failure; cleared state; GET
operand/LEA edits; later physical-byte mutation; SET/GET/LEA failures and retries.

Explicit assertions derive initial physical/owner/ID/aligned states, ascending
GET addresses, two-pass write order, callback-independent sync, selected failure
and removal prefixes, ID consumption, array replacement boundaries, numeric
index truncation, sticky GET suppression and dropped nested-expression expiry.
Other graph visits and unchecked states remain native regression evidence.
Registry memberships and aligned keys are sorted; callback/allocation/byte
order is exact. Engine copies observe protected metadata without modifying
the Context and are destroyed before callback execution resumes.

The matrix demonstrates final discarded-chain expiry; it does not independently
derive every intermediate local AST lifetime. Add a focused native/Rust witness
for captured prior-array retention during replacement callbacks and expiry at
the next byte/return before declaring implementation complete. Add binding-free
direct/scoped tests, unconfigured engine and empty-area precedence, nested
state on success/failure and explicit Rust borrow errors. SET const-operand
mutation is not exposed by the existing Rust callback API and remains excluded.
Finite witnesses do not establish complete API or application equivalence.

## Implementation and validation after approval

1. Copy the frozen adapter into a new reference, changing only its DLL path.
   Analyze/bridge that one unit and record all frozen inputs before production
   edits. Preserve this observer, model, observations and source fingerprints.
2. Implement only the shared staged concretization and captured-address read
   seam. Keep callback-free registry/seeding paths and dependencies unchanged.
3. Add focused native/Rust ownership witnesses and binding-free tests for the
   direct/scoped/automatic routes, errors, retries and successful prefixes.
4. Require exact build/diff, bridge-inclusive benchmark, all four shadow modes
   and every gate check. Rebuild/replay all 41 retained adapters and run locked
   offline workspace checks. Update the measured map and stop after this unit.
   Fixture timing will not measure ARM execution or whole-application speed.

## Preservation and reproduction

This checkpoint archives the initial 4,500-file dirty boundary. Only MAP,
HANDOFF and DECISIONS may change, with exact before-images; 4,497 other files,
production Rust, Cargo files, frozen plans, generated bindings, recordings and
historical evidence retain their bytes. All 39 source-lock entries, 51 native
source fingerprints, pinned checkout and observer/dependency DLLs are checked.
Historical reports and preservation boundaries are not resealed.

All 41 retained adapters are rebuilt and freshly match 59,653 native/Rust
cases. The [measured map](memory-concretization-planning/PORT_MAP.md) retains
every recording source pin. Workspace fmt, locked offline all-target check,
warnings-denied Clippy, 722 tests and release compilation pass. No new bridge,
Rust diff/gate, benchmark, source activation or application lift is claimed.

Use separate processes for native compilation and DLL-loaded verification:

```powershell
python rust/memory-concretization-planning/build.py
$concretizationPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$concretizationPythonRoot;$env:PATH"
python rust/memory-concretization-planning/verify.py
```

Phases: `native`, `workspace`, `retained`, `map`, `report`. Evidence is written
once and rejects changed bytes. Stop here for approval of the concrete unit
before bridge generation or production implementation.
