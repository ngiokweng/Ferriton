# Callback-aware direct memory symbolization

Claim `codex-memory-symbolization-plan-2026-11-24` prepares ADR-072 after
ADR-071. This checkpoint proposes one concrete native-backed unit. Approval
of this plan precedes bridge generation and production changes.

## Proposed unit

Add `ArmContext::symbolize_memory(&mut MemoryAccess, String)` and the matching
scoped `CallbackContext::symbolize_memory`, returning the existing
`VariableHandle`. Include bitvector, aligned, array and combined array/aligned
configurations of the direct single-access operation. Preserve the explicit
callback-free seeding API and standalone registry helpers. Reuse existing
production crates; no new production dependency is required.

The mutable operand exposes changes made by GET callbacks and LEA refresh,
as the existing Context memory-AST API does. Keep the address/size captured
before that read separate from the live operand. The operation creates no
instruction effects or attachment sweep. The memory-area overload,
instruction-associated memory allocation, other automatic concretization
allocations, callback-list/mode/Context lifecycle mutation during dispatch,
BasicBlock simplification, segment arithmetic, ARM execution/IR, solver and
LLVM remain subsequent work.

## Analysis, risks and order

The [frozen rust-anything analysis](memory-symbolization-planning/analysis.json)
has one package, `adapter` (order 1), and one ready wave-0 PyO3 unit,
`memory_symbolization.py`, the sole `start_here` candidate. It has no kept or
blocked units and no dependencies with missing or unknown Rust fits. That
classification describes the verification adapter; it does not classify the
remaining full Triton library as migrated.

Before implementation, read the risk sites at
`memory-symbolization-planning/adapter/memory_symbolization.py:32-43` and the
[primary-source research](research/memory-symbolization-contracts.md).
String-offset warnings concern selector tuple lookup, not slicing Unicode.
The unordered-iteration warning concerns exact key-set comparison; output
row order is observable. Preserve decoded keys/selectors, Python's last-value
rule for duplicate decoded keys, strict integer flag tokens, and the exact
invalid-request JSON string. Booleans and floating-point tokens are invalid
flags. The native alias is UTF-8 `outer 雪`. No regular expressions are used.

Implement this direct operation before its area overload and before routing
the remaining implicit instruction/concretization allocators through hooks.
The existing graph, variable/byte registries, array support, LEA reader and
staged expression allocator are prerequisites already present in Rust.

## Source-derived operation

The pinned native source is `0ff0315021c416995e169334b25eb84f818caaeb`.
The research cites each native stage and corresponding existing Rust seam.

1. Check symbolic-engine availability, capture the supplied address and
   byte size, and read using the live mutable operand with GET callbacks and
   LEA refresh. No outer ID has been consumed. Native reads the post-callback
   operand, while subsequent variable origin and byte positions use the
   captured address/size. A widened read can fail value validation later.
2. Reserve and immediately weak-publish one MEMORY variable at the captured
   origin/width. Build its zero-valued AST, then validate and update its value
   using the captured concrete read. Keep the variable node through every
   allocation and until return/unwinding.
3. Perform one raw physical SET on an undecorated MemoryAccess reconstructed
   from that variable's origin and width, before outer expression allocation.
   The callback sees the published, updated variable and prior owners. Keep
   the captured write value despite nested variable changes. Reuse the raw
   writer; ordinary Context writes also concretize state and are unsuitable.
4. In aligned non-array mode, allocate a MEMORY expression with comment
   `Aligned optimization` through the staged allocator. Set origin from the
   live operand, but install the cache entry at captured address/size. Keep
   overlapping-cache invalidation and ONLY_ON_SYMBOLIZED filtering. Array
   mode suppresses this aligned allocation.
5. Extract and install byte expressions in descending offset order, wrapping
   the captured address as u64. Each MEMORY expression has exact comment
   `Byte reference` and a one-byte undecorated origin. Reserve before symbolic
   callbacks, publish after success, then install the completed byte. Direct
   symbolization does not perform assignment's root-width validation.
6. For array bytes, obtain the current array immediately before building
   STORE. Lazily allocate the VOLATILE ARRAY root with callbacks if absent.
   Capture the reference used by the outer STORE before dispatch, then install
   the successful returned STORE owner as current array before setting origin
   and installing the byte-table entry. Numeric indices use the captured
   array's current index width, initially GPR width; a callback may replace
   the array with another width. The byte table retains u64 keys. Nested
   changes and partial failures survive.
7. Return the outer variable after the last successful byte. There is no
   second physical write. A retained variable can outlive all variable-bearing
   AST roots and report the native dead-value error. Preserve concrete-kind
   suppression after errors and independently consumed variable/expression IDs.

Do not retain CPU, registry, graph, variable or callback-list borrows across
user code. Add short registry continuations for variable creation/value
update, aligned installation, lazy-array retrieval/installation and completed
byte installation as needed. A memory value-update seam should report a
caller-held mutable variable borrow explicitly, following the register seam.
Keep the existing callback-free APIs available with their established behavior.

## Frozen evidence and its limits

The [native receipt](memory-symbolization-planning/native-results.json) freezes
3,520 scenarios across ARM32/AArch64, 1/2/4-byte accesses, four memory-mode
combinations, optimized/unoptimized ASTs, absent/pre-existing owners and normal/
wrapping u64 addresses. A plain 64-byte matrix covers the 512-bit boundary.
Eighteen callback modes cover replacements, wrong widths, null returns,
nested volatile creation and symbolization during GET/SET/simplification,
initial/read/write/late failures, variable mutation, retargeting, shrinking
and oversized reads.

Each scenario has one baseline and ten fresh deterministic comparisons:
35,200 comparisons plus 3,520 baseline calls. Four valid transport variants
and 84 malformed requests produce 3,608 frozen bridge inputs. The finite
model checks 179,472 explicit assertions per pass across 195,200 observation
rows, deriving captured physical values, publication, selected weak lifetimes,
counter consumption, callback suppression and installation metadata. The
recorded observations and inputs are immutable; no behavior waiver or float
tolerance has been introduced.

An [independent supplement](memory-symbolization-planning/extras/results.json)
adds 256 scenarios, each with ten fresh comparisons: ONLY_ON_SYMBOLIZED
filtering and actual post-GET LEA refresh, across architectures, small widths,
mode configurations, optimization, prior state and wrapping addresses.
Its explicit assertions, including determinism, total 10,992. It reuses the
frozen fixture through a separate DLL and preserves that fixture byte for
byte. These are additional native witnesses, not another migrated Rust unit.
After approval, cover the supplement in binding-free Rust integration tests
and compare those observed fields with its frozen native rows.

A [second supplement](memory-symbolization-planning/array-width/results.json)
adds 32 scenarios with ten comparisons each and 736 explicit checks including
determinism. A callback replaces the lazy array with an 8- or 16-bit-indexed
array. Direct symbolization succeeds using that width; later public memory
projection fails with the exact index-width error. This freezes the boundary
between the current array's sort and the architecture's GPR width without
changing either preceding observer or its frozen evidence.

Only asserted fields are independently derived. AST traversal, unchecked
weak memberships, root-kind/value projections and other unchecked fields
remain exact native regression evidence. Unordered registry memberships are
sorted for observation; callback and row order remain exact. These finite
witnesses do not establish complete API or application equivalence.

## Implementation and verification after approval

1. Copy the frozen adapter to a reference, changing only its observer DLL
   path. Analyze and bridge this one unit. Record all 3,608 frozen inputs
   before production edits, keeping the source-pinned observer unchanged.
2. Add the two Context APIs and the short shared registry seams described
   above. Route every expression allocation in this direct operation through
   existing staged simplification. Preserve the different times at which
   aligned entries, lazy arrays and byte owners become visible.
3. Add binding-free tests for raw-write capture, nested ID consumption,
   partial byte failures, width/root-sort failure timing, original-node
   lifetime, post-return dead values, mutable operand/LEA refresh, aligned
   cache keys versus origin metadata, ONLY_ON_SYMBOLIZED and array u64/GPR
   index differences. Match the supplemental witnesses. Test explicit Rust
   caller-held borrow errors separately from native equivalence claims.
4. Build, exact diff, benchmark including bridge transport, four shadow
   modes and gate. Require every recorded case and gate check to pass. Replay
   all 38 retained adapters, run locked workspace checks, update the measured
   map and stop after this unit. Report fixture timing as fixture timing.

## Preservation and reproduction

The initial 3,964-file dirty boundary is preserved in 3,961 unchanged files
plus three exact documentation before-images. Production Rust, Cargo files,
source locks, historical plans, recordings, generated wrappers, verifiers
and the existing dirty work remain unchanged. All 39 source-lock entries,
50 researched native sources, the pinned checkout and native DLL identities
are checked. Historical verifiers retain their original boundaries.

All 38 retained adapters are rebuilt and freshly replayed against native code
and Rust: 47,451 exact cases in each. The isolated
[measured map](memory-symbolization-planning/PORT_MAP.md) preserves recording
source pins. Workspace fmt, locked offline all-target check, warnings-denied
Clippy, 690 tests and release compilation pass. This plan claims no new Rust
bridge, diff, gate, benchmark, source activation or performance gain.

Reproduce from the repository root, keeping build and DLL-loading phases in
separate processes:

```powershell
python rust/memory-symbolization-planning/build.py
python rust/memory-symbolization-planning/extras/build.py
python rust/memory-symbolization-planning/array-width/build.py
$memoryPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$memoryPythonRoot;$env:PATH"
python rust/memory-symbolization-planning/verify.py
```

Verification phases are `native`, `extras`, `array-width`, `workspace`,
`retained`, `map` and `report`. Evidence is written once; subsequent runs reject changed evidence.
The report hashes the current plan, research, map/handoff/decisions,
verification sources, corpus and receipts.

## Approval checkpoint

Approve this direct single-access unit before bridge generation and production
implementation. Native allocation failure, counter wraparound, invalidated
raw references, inconsistent private state, unsupported forged metadata,
cyclic graphs and unbounded callback recursion remain outside the established
boundary. Existing Rust borrow conflicts remain explicit errors. No original
source binding is activated by this plan or the proposed verification bridge.
