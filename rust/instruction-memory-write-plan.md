# Instruction-associated memory creation and operand dispatch

Claim `codex-instruction-memory-write-plan-2026-11-23` prepares one bounded
native planning checkpoint after ADR-061. The user's rust-anything continuation
authorizes this planning work. Review this concrete unit before generating a
bridge or changing production Rust.

## Proposed unit and order

Extend the existing binding-free `SymbolicRegistry`, ARM Context and scoped
callback view with direct memory expression creation and complete
OperandWrapper expression-creation dispatch. The register branch reuses the
ADR-061 register-creation implementation. Immediate destinations retain the
native invalid-operand error; a default Register follows ordinary register
validation. The two memory paths
share one implementation rather than independent byte/array evaluators.

The implementation needs no new production crate, dependency, solver, LLVM
component or unsafe ownership. It reuses the existing graph, weak expression
registry, byte owners, aligned cache, array history, CPU traits, instruction
effects, live-ID attachment and concrete callback dispatcher. The only new
crate proposed is a generated PyO3 characterization bridge outside production
dependency paths.

The analyzer result is frozen at
[analysis.json](instruction-memory-write-planning/analysis.json). It analyzes
the bounded Python characterization facade rather than native C++; the
repository's accepted whole-library architecture remains defined by ADR-001
and ADR-005. This adapter is the first and only package, wave zero,
`instruction_memory_write.py`, using PyO3. No package from the original C++
library is silently classified as portable by that adapter analysis.

The analyzer lists one ready unit and no kept/blocked units or external
dependencies in this facade slice. Its risks are grounded in the facade's
current source, rather than evidence of a new production dependency:

| Risk | Source | Required handling |
| --- | --- | --- |
| String offsets, high | `instruction_memory_write.py:31`, `:32` | Retain JSON field names and full UTF-8 native output; no UTF-16 indexing is introduced. |
| Unordered iteration, high | `instruction_memory_write.py:29` | Validate the exact key set independently of object order; preserve native effect order subject to ADR-029's equivalent-key boundary. |
| Dynamic types, medium | `instruction_memory_write.py:29`, `:34` | Reject booleans/floats as integer selectors; preserve duplicate-key JSON and malformed-request behavior. |
| Exceptions, low | `instruction_memory_write.py:27` | Keep transport rejection separate from the exact native errors captured inside observation rows. |

Within this unit, proceed in this order after approval:

1. Copy the [frozen facade](instruction-memory-write-planning/adapter/instruction_memory_write.py)
   to `rust/reference/instruction_memory_write.py`, changing only its native
   build path to the repository-relative planning directory. Analyze and
   bridge this one export into `rust/instruction-memory-write-unit`. Record
   every [frozen input](instruction-memory-write-planning/inputs.jsonl) before
   production edits. Preserve the observer, source pins, model and expected
   outputs. Additional generated cases must also pass.
2. Factor the memory-creation preparation stages in the existing registry.
   Snapshot the address, size and attachment start ID; perform optional
   aligned allocation/insertion and reset the attachment boundary; install
   descending byte owners or array stores. Preserve caller comment prefixes,
   original operand metadata and weak lifetimes. Do not change assignment or
   symbolization's existing comments, validation or fixed-address contracts.
3. Add callback-free direct registry creation using the existing CPU traits
   and `&mut Instruction`. Complete each implicit valid segment/base/index
   read in order, publish the full store effect, synchronize physical memory,
   allocate the final original-store expression and attach live IDs through
   the existing helper. Return the actual final shared expression owner.
4. Expose memory creation through `ArmContext` and `CallbackContext` using
   ADR-061's `InstructionHandle`. Ordinary decorated register reads complete
   before a brief fallible instruction borrow publishes each input. Publish
   the store before the existing raw `write_physical` boundary. No registry,
   CPU, AST or instruction borrow crosses callback dispatch. Evaluate the
   source after implicit reads and capture that value for raw synchronization.
5. Add complete operand dispatch to registry, Context and scoped view. Forward
   memory to this new path and registers to the existing path; reject other
   public tags before allocation. Context's missing-engine error takes
   precedence over operand inspection. Keep existing APIs available.
6. Write focused typed tests using both real ARM CPUs for ownership, exact
   node identity, shared callback instruction access, descending IDs, lazy
   array initialization, aligned exclusions, variable reevaluation, width
   errors and partial publication. Keep bridge implementation in `src/port.rs`
   and generated wrappers tool-owned. Run build, exact diff, bridge-inclusive
   benchmark, four shadow modes and gate. Rebuild/replay retained adapters,
   run appropriate gates and locked offline workspace checks, update the map
   and handoff, then stop at this unit's implementation checkpoint.

## Observable rules

The [primary-source research](research/instruction-memory-write-contracts.md)
cites the pinned native implementation and current Rust dependencies. Read its
risks before implementation. Required behavior includes:

- There is no creation-time exact-width guard. A wider root can succeed if
  its evaluated value fits the destination. Preserve that wider exact node
  in the store effect and final expression. A value that does not fit fails
  later in the CPU setter, after byte owners and instruction effects exist.
  A too-narrow root can fail at extraction after optional aligned allocation.
- Aligned mode outside array mode allocates `Aligned optimization - ` plus
  the supplied comment before inserting the cache entry. Reset the attachment
  start ID after that allocation, excluding its owner and optimized auxiliary
  IDs. ONLY_ON_SYMBOLIZED may skip a concrete cache entry after allocation
  and overlap invalidation. It does not suppress ordinary byte owners here.
- Split bytes from highest offset to lowest, use wrapped concrete u64
  addresses, retain little-endian extraction and `Byte reference - ` comments.
  Preserve one-byte/full-width extract identity and source-defined optimization
  mutations. Do not add cache invalidation that native byte insertion omits.
- Array mode starts with a lazy volatile ARRAY when needed, then retains
  STORE/reference history in descending byte order. The lazy ARRAY falls
  inside this call's attachment range. Each byte's origin remains a concrete
  one-byte MemoryAccess even when its root is an array STORE.
- Array indexes use the existing LEA, or a GPR-width constant of the captured
  address, plus a GPR-width byte offset. SYMBOLIZE_STORE off freezes the
  completed index's current value; on retains the live index graph. Construct
  and validate the addition before freezing. A wrong-width LEA can therefore
  fail with either mode choice. Do not reuse the fixed-address array helper
  unchanged.
- Creation consumes an existing LEA without initializing or refreshing it.
  A missing LEA stays missing. Valid segment/base/index operands still produce
  decorated implicit reads in that order; foreign architecture IDs are
  skipped. Scale and displacement do not create immediate effects. Segment
  arithmetic itself remains a separate contract.
- Byte owners precede implicit reads; completed implicit reads precede the
  store effect; the store precedes raw memory-write callbacks and physical
  storage. Publish each stage only when reached and retain earlier changes
  after errors. Do not substitute assignment's early width validation or the
  ordinary Context memory setter's concretization.
- Raw write callbacks see installed symbolic owners, completed effects and
  old physical bytes. Physical storage receives the value captured before
  dispatch even when callbacks mutate live variables or ownership. There is
  one scalar callback, not one callback per byte; no automatic LEA refresh
  occurs on writes. Failed callbacks retain sticky same-kind suppression.
- Only after successful physical synchronization, allocate `Original memory
  access - ` plus the comment, copy the full origin, then attach live IDs in
  increasing order using current instruction metadata. Preserve callback
  mutation, nested allocations, exact aliases and expression taint. Do not
  recompute instruction taint or restore owners after callbacks.

## Evidence and preservation

The observer, finite independent model, input corpus, source/binary fingerprints
and repeated native observations live in
[instruction-memory-write-planning](instruction-memory-write-planning/).
The final [validation report](instruction-memory-write-planning/validation.json)
is the source for measured scenario, invariant and replay counts. Full printer
strings and fields not asserted by `corpus.validate` are native regression
evidence. Finite witnesses do not establish universal equivalence.

The native observer repeats **1,276 scenarios ten times identically**, with
**126,198 independent invariant assertions per pass**, **73,662 semantic rows**
and **45,720 exact printer rows**. The **1,430 frozen inputs** comprise these
scenarios, four valid transport variants and 150 malformed requests.

| Native family | Scenarios | Focus |
| --- | ---: | --- |
| Memory | 960 | Eight standard scalar sizes, ten mode configurations, six source forms, narrow/wide roots, aligned readback and array indexes |
| Callback | 156 | Captured values, live source/LEA mutation, nested allocations, owner removal/concretization, metadata/taint, partial failures and sticky suppression |
| Wrapper | 64 | Complete memory/register delegation and exact immediate/default-register errors |
| Safe failures/custom witnesses | 48 | Missing engine, width errors, default zero-byte and custom bit ranges, lazy array attachment, wrapped addresses and valid segment reads |
| Sequences | 48 | Repeated/overlapping stores, physical-byte preservation, owner membership, metadata retention and cache invalidation |

Memory cases use existing symbolic-array state seeded by the ordinary Context
setter; a separate fresh-array witness verifies lazy ARRAY attachment. Cases
with existing and missing LEAs are explicit. The model checks only its stated
invariants: arithmetic, ownership IDs, selected identity/metadata, cache behavior,
callback stages and publication. It does not independently derive printer text
or every AST property. Native error strings are frozen exactly. No float
tolerance or known-difference exception is introduced.

The repeated same-address/same-size store witness observes ADR-029's accepted
equivalent-key membership boundary. Native allocation can reverse the two AST
pointer tie positions. The observer preserves native MemoryAccess comparator
order and orders only those equivalent-key members by old/current input
identity, checking both members and their exact values. This is an explicit
characterization-transport ordering rule, not a production sorting change or
a claim to reproduce native allocator addresses.

The baseline archives exact before-images of `MAP.md`, `HANDOFF.md` and
`DECISIONS.md` and hashes all other prior nonignored repository files. This
preserves existing dirty work, ADR-061's completed implementation, Cargo
manifests/lockfile, production source, earlier plans, observers, model sources,
wrappers, recordings and verification scripts. The verifier separately checks
the pinned source checkout, all source-lock entries and native library pins.
Older verifiers retain their historical preservation boundaries; do not
rewrite them to accept this later documentation checkpoint.

The 33 retained characterization adapters cover 41,700 recorded cases.
Fresh native and rebuilt Rust replay, workspace checks and a regenerated
tool map are captured separately. Historical diff receipts are reused only
after byte-matching current ports; they are identified as prior receipts.
No new Rust diff, gate, source activation or benchmark is claimed at this
planning stage.

Reproduce from the repository root with the retained isolated Python runtime:

```powershell
$memoryPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$memoryPythonRoot;$env:PATH"
python rust/instruction-memory-write-planning/build.py
python rust/instruction-memory-write-planning/verify.py
```

Verification phases are `native`, `workspace`, `retained`, `map` and `report`.
They run in separate processes so loaded Windows DLLs do not block compilation.
Frozen artifacts reject changed contents instead of silently updating expected
behavior. At this checkpoint, run only after the native observer has been built.

## Boundaries and next checkpoint

Include safe public memory metadata, supported scalar sizes, default zero-byte
operands, width errors, wrapped addresses and supplied LEA graphs according to
their native behavior. If a public edge cannot be safely characterized, name
that limitation before implementation; do not classify it as private malformed
state. Rust caller-held instruction borrow conflicts return explicit errors
and remain outside native equivalence.

Keep native null dereferences, empty attachment-vector undefined behavior,
ID-counter wraparound, allocation failure and inconsistent private state
excluded. ADR-029's allocator-dependent equivalent-key pointer order remains
outside portable equivalence. Arbitrary external mutation of the destination
operand during callbacks requires its own ownership design. Callback-list or
Context-lifecycle mutation during dispatch, simplification/other symbolic
callbacks, segment address arithmetic and ARM instruction execution/IR remain
separate. Solver and LLVM capability decisions stay open.

Stop after this concrete planning checkpoint for approval of this single unit
under rust-anything. Source activation and subsequent units require their own
go-ahead.
