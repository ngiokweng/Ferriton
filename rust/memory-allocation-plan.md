# Callback-aware instruction memory allocation

Claim `codex-memory-allocation-plan-2026-11-24` prepares ADR-076 after the
ADR-075 memory-area symbolization implementation. This is the concrete
planning checkpoint for one unit; bridge generation and production
implementation follow approval of this scope.

## Proposed unit

Route the existing `ArmContext::create_memory_expression` operation through
callback-aware expression allocation, including the scoped `CallbackContext`
entry and the memory arm of `create_expression` (native OperandWrapper
dispatch). Cover bitvector, aligned, array and combined storage, implicit
effective-address register reads, raw physical synchronization and instruction
attachment in this operation. Preserve ONLY_ON_SYMBOLIZED, SYMBOLIZE_STORE,
AST optimization, weak ownership, reentry and partial failure behavior.

Reuse Context's staged allocator, the existing AST graph, short registry
installation methods and live-ID instruction attachment. No new production
crate or dependency is needed. Keep callback-free registry and explicit
seeding APIs separate. Other concretization allocations, callback-list/mode/
Context lifecycle mutation, BasicBlock simplification, segment arithmetic,
ARM instruction execution/IR, solver and LLVM remain separate units.

## Analysis and order

The [frozen rust-anything analysis](memory-allocation-planning/analysis.json)
describes one package, `adapter`, and one ready wave-0 PyO3 unit,
`memory_allocation.py`, the sole `start_here` candidate. There are no kept or
blocked adapter units and no dependency with unknown or missing Rust fit.
This classification covers the observation transport, not the remaining
Triton library migration. The production operation reuses existing crates.

Read the analyzer's transport risk sites in
`memory-allocation-planning/adapter/memory_allocation.py:36,38,42` and the
[primary-source research](research/memory-allocation-contracts.md) before
implementation. Tuple lookup of decoded selectors is not Unicode slicing.
Exact key sets are compared independently of order; row order remains
observable. Preserve duplicate decoded keys with Python's last value,
escaped keys, strict integer flag tokens, malformed-JSON handling and the
distinction between transport rejections and native exceptions. There are
no regular expressions or application text patterns in this adapter.

## Native operation and implementation sequence

The pinned native commit is `0ff0315021c416995e169334b25eb84f818caaeb`.
The operation is `engines/symbolic/symbolicEngine.cpp:979-1046`, with
Context checks at `context/context.cpp:809-817`. Follow the full research
citations and source files before editing production code.

1. Capture the supplied address, size and next expression ID. In aligned
   mode without array mode, allocate and install `Aligned optimization - `
   plus the comment, then reset the attachment start to the current next ID.
   This excludes that allocation's auxiliaries and nested IDs from the
   outer sweep; independently completed nested attachments still remain.
2. Process bytes in descending offset order. Extract each from the original
   input root, allocate `Byte reference - ` plus the comment, set its byte
   origin and install its owner. Addresses wrap as u64 on both targets.
   Replacements can change aligned, byte and final roots independently;
   preserve successful prefixes and consumed IDs after any later failure.
3. In array mode, construct the effective index before obtaining the current
   array. Preserve explicit LEAs, GPR-width offsets, SYMBOLIZE_STORE and the
   native AST optimization order. Lazy ARRAY and byte STORE allocations both
   dispatch symbolic callbacks. Install the current array before setting
   its origin and byte owner. A scalar or different-index-width replacement
   can fail during this or the next byte; do not add eager validation.
4. After all bytes succeed, read valid segment, base and index registers
   sequentially, publishing each input only after its callback-aware read.
   Publish the original-node store effect, evaluate that node at this stage,
   then dispatch one raw SET using the captured value. This write must not
   concretize symbolic owners. A failing SET leaves earlier owners/effects
   and callback suppression intact.
5. After physical synchronization, allocate `Original memory access - `
   plus the comment from the then-current original input. Set its full
   memory origin; sweep currently live IDs from the saved attachment start,
   stamping current instruction metadata. Preserve duplicates and return
   the actual vector tail, which can be a nested expression.
6. Release Context, CPU, registry, AST, instruction and callback-list borrows
   before user callbacks. Preserve the native previous-byte expression
   local through the next allocation and the last byte through final
   callbacks. Preserve extracted-node and array-cell temporary lifetimes
   as described in the research; do not retain all prior expressions.

Bad-width LEA behavior requires care: `bv(0x1000, 8)` truncates to zero.
With AST_OPTIMIZATIONS, `bvadd` can return its GPR-width offset through the
zero shortcut before width validation. Without it, the same operands fail.
Do not replace this behavior with an unconditional LEA-width check or adapt
instruction indices to a replacement array's index width. These are native
behaviors to preserve, not intentional behavior changes.

## Frozen evidence and its limits

The [native results](memory-allocation-planning/native-results.json) and
[validation](memory-allocation-planning/validation.json) contain the measured
counts. The observer covers both ARM targets and direct/wrapper calls;
one-, four- and 64-byte operands and wrapping u64 addresses; all four storage
configurations; optimized/unoptimized ASTs; prior owners and instruction
effects; constant and symbolic inputs; ONLY_ON_SYMBOLIZED and SYMBOLIZE_STORE.

There are 5,120 scenarios, 51,200 deterministic comparison calls and 5,120
baseline calls. Four valid JSON variants and 108 malformed requests produce
5,232 frozen future bridge inputs. The model checks 129,168 explicit
assertions across 375,744 observation rows per pass. All 2,560 direct/wrapper
pairs agree exactly.

The callback matrix targets the first allocation, first/middle/last byte and
final original allocation. It covers constant, wrong-width, array-width and
null replacements; symbolic exceptions after nested creation; retained or
dropped nested volatile results; nested memory creation; metadata changes;
owner removal; implicit-read exceptions and nested creation; raw-write
exceptions, nested creation and input-variable mutation. Additional cases
cover extension auxiliaries, bad LEA widths, too-small inputs and larger
inputs whose evaluated value either fits or exceeds the concrete access.

The independent model checks explicit ID/owner/attachment layouts,
aligned exclusion of nested IDs, duplicate attachments and actual-tail
returns; selected prefix failure states, physical bytes, implicit inputs,
raw-write capture, suppression on retry and previous-byte local lifetime.
Every direct/wrapper pair must have identical complete observations, and
every scenario has a baseline and ten deterministic comparisons.

Only explicit `corpus.validate` assertions are independently derived.
Unchecked AST traversal, expression metadata and array-chain details remain
exact native regression evidence. Equivalent store-key pointer ties use
the existing ADR-029 original-node identity convention; registry memberships
are sorted, while callback and attachment order remain exact. No float
tolerance or known-difference waiver is introduced.

The model does not independently derive every mutable graph or temporary
AST/variable lifetime. Source-derived extracted-node and array-cell lifetime
requirements need focused native/Rust implementation witnesses before this
unit is complete. The matrix uses one ordered symbolic callback; callback
list/mode/lifecycle mutation and arbitrary graph edits remain outside scope.
Finite witnesses do not establish complete public API or application equivalence.

## Implementation and verification after approval

1. Copy the frozen adapter to a new reference, changing only its DLL path.
   Analyze and bridge this one unit, then record all frozen inputs before
   production edits. Keep observer, model and observations immutable.
2. Replace callback-free Context preparation/finalization with short staged
   operations around the existing callback-aware allocator. Keep standalone
   registry behavior, current modes and production dependencies unchanged.
3. Add binding-free tests for direct/scoped/wrapper paths, unconfigured
   Context precedence, aligned exclusion, descending ownership, lazy arrays,
   index widths, nested state, raw-write capture, final-tail attachment,
   failure suppression and independently consumed IDs. Add focused native
   and Rust lifetime witnesses where the existing finite model is silent.
   Keep explicit Rust borrow-conflict errors outside native-equivalence claims.
4. Require exact build/diff, bridge-inclusive benchmark, four shadow modes
   and every gate check for the new unit. Rebuild/replay the 40 retained
   adapters, run locked offline workspace validation, update the measured
   map and stop after this one unit. Fixture timing does not measure ARM
   execution or whole-application speed.

## Preservation and reproduction

The initial 4,320-file boundary is archived and hashed by this checkpoint.
Only MAP, HANDOFF and DECISIONS may change, with exact before-images; production
Rust, Cargo files, prior plans, generated bindings, recordings and historical
verifiers retain their bytes. Source locks, researched native sources,
the pinned checkout and dependency DLL identities are checked. Historical
reports are not resealed.

All 40 retained adapters are rebuilt and freshly match 54,210 native/Rust
cases. The measured map retains their recording source pins. Workspace fmt,
locked offline all-target check, warnings-denied Clippy, 712 tests and
release compilation pass. All 39 source-lock entries and 51 researched
native source fingerprints remain checked. The preservation audit matches
4,317 prior files in place and three exact documentation before-images.

Reproduce from the repository root with native builds and DLL-loaded phases
in separate processes:

```powershell
python rust/memory-allocation-planning/build.py
$allocationPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$allocationPythonRoot;$env:PATH"
python rust/memory-allocation-planning/verify.py
```

Phases are `native`, `workspace`, `retained`, `map` and `report`. Evidence is
written once and later runs reject changed bytes. The measured map retains
all recording source pins through isolated copies. This plan claims no new
Rust bridge, diff, gate, shadow, benchmark or source activation.

## Approval checkpoint

Approve this concrete unit before bridge generation or production
implementation. Keep existing exclusions for native allocation failure,
ID-counter wraparound, unsupported forged metadata, inconsistent private
state, invalidated raw references, cyclic graphs and unbounded recursion.
No original source binding is activated by the proposed verification bridge.
