# Instruction-associated register and volatile expression creation

ADR-060 proposes one bounded unit after ADR-059. Claim
`codex-instruction-expression-plan-2026-11-23` completes native planning;
production implementation awaits approval of this concrete plan. The target
remains the binding-free ARM32/AArch64 Rust library. The original is
`rust/oracle-native/triton-pinned`, commit
`0ff0315021c416995e169334b25eb84f818caaeb`.

## Scope and port order

Implement the native equivalents of `createSymbolicRegisterExpression` and
`createSymbolicVolatileExpression`, their shared instruction attachment, and
Context/scoped-callback entry points. Reuse `SymbolicRegistry`, the existing
graph and expression handles, canonical CPU metadata, `Instruction`, effect
sets, modes and concrete callback dispatch. Production needs no new crate,
dependency, parallel graph, evaluator, solver, LLVM service or unsafe ownership.

The [combined analyzer](instruction-expression-planning/analysis-combined.json)
lists `instruction_expression.py` as `start_here`: package `candidate`, first
and only package, wave zero, PyO3 verification bridge, one ready unit, no kept
or blocked units, and no external dependencies in this adapter slice. The
32 already ported adapters and their 40,479 cases measure characterization
coverage; they do not establish complete Triton public API or ARM execution
coverage. Solver and LLVM capability decisions remain open outside this slice.

Within the proposed unit, proceed in this order:

1. Add a live-ID instruction attachment helper to the existing registry.
   Capture the start ID before any parent read or allocation; after successful
   publication, visit every still-registered, live new ID in increasing order.
   Call the existing `Instruction::add_symbolic_expression` for each exact
   shared owner. Return the vector's actual final handle, including a previous
   tail if callbacks removed all newly eligible entries. Keep the weak registry
   and current allocator; do not create a second strong-owner registry.
2. Provide volatile creation through that helper. Reuse `new_expression`,
   including its extension extraction, recursive comments, root mutation and
   generated volatile references. Accept existing non-null graph roots,
   including logical and zero-width metadata/array/statement roots. No scalar
   width validation belongs in this entry point. Preserve the existing safe
   null error when AST optimizations are disabled.
3. Factor assignment insertion so it follows CPU **ID-based flag detection**
   and the original size switch. Creation uses `zero_extend=true`; existing
   symbolization continues using `false`. Preserve the native byte/word
   placement rules for public custom operands, canonical parent resolution,
   and wrapped-positive extension arithmetic under ADR-020. Do not reuse
   the current width-one flag shortcut or generalized offset insertion
   without making this new path faithful to the native source.
4. Build register creation in stages: prepare the inserted node and new
   expression; assign its canonical parent owner; capture its concrete value;
   dispatch the raw CPU write; publish the original operand/input node as
   the written effect; then attach live IDs. Retain partial state on errors.
   Reuse `assign_register_expression` for validation/metadata/ownership.
   Provide callback-free direct registry methods using `&mut Instruction`.
5. Expose callback-safe Context and `CallbackContext` methods. For these new
   methods, use a shared `Rc<RefCell<Instruction>>` target (a documented alias
   is sufficient), allowing a callback to inspect or append to the same
   instruction. Borrow it only during the brief publication/attachment stages.
   Hold no instruction, registry, AST or CPU borrow across callback dispatch.
   Use fallible borrow acquisition for conflicting caller-held borrows; this
   Rust ownership misuse is outside native equivalence and must return an
   explicit error rather than panic. Existing public signatures stay available.
6. After approval, copy the combined
   [candidate adapter](instruction-expression-planning/candidate/instruction_expression.py)
   to `rust/reference/instruction_expression.py`. Replace only its initial
   adapter and native-build paths with repository-relative equivalents; retain
   the frozen initial adapter as the shared initial transport. Analyze and
   bridge this one export as `rust/instruction-expression-unit`. Record all
   [1,010 frozen inputs](instruction-expression-planning/combined-inputs.jsonl)
   before production edits, preserving both existing observer DLLs, their
   source fingerprints, observations and every older recording. Any generated
   additional cases must also pass. Port the bridge in `src/port.rs` only;
   generated bindings remain tool-owned. Production belongs in existing cores.
7. Add focused typed tests on both real ARM CPUs, then run build, exact diff,
   bridge-inclusive benchmark, four shadow modes and gate. Rebuild/replay all
   32 retained adapters, run affected gates and locked offline workspace
   checks. Update the map and handoff, and stop at this unit's implementation
   checkpoint. Source activation and the subsequent unit need their own
   go-ahead.

## Observable rules

The [primary-source research](research/instruction-write-contracts.md) cites
the native creation, CPU, callback, expression and instruction implementations.
The following rules are requirements for implementation:

- Resolve the canonical parent before insertion. CPU register ID determines
  flag status. A one-bit custom GPR is not a flag; a flag ID with custom
  byte/dword metadata still takes the flag branch. Canonical parent metadata,
  rather than the destination's mutable field or own-ID validity, controls
  ownership and physical writes.
- Flags pass the input through. Byte destinations with low zero preserve
  parent bits above bit seven; **any nonzero low** uses the native fixed
  middle-byte layout. Word insertion always replaces the low word. For
  sizes 4/8/10/16/32/64, assignment zero-extends by parent width minus the
  **input node's** width, including the existing wrapped-positive domain.
  AArch64 Wn writes therefore clear upper Xn bits. Operand decorators remain
  metadata on the written effect; they do not transform the assignment input.
- Parent preservation reads use ordinary callback-enabled register AST reads
  and do not become instruction inputs. Start-ID capture precedes those
  callbacks. A failed parent read publishes no written effect or attachment.
- Parent assignment validates width before changing kind/origin, installs a
  mutable register owner, then synchronizes physical state. Immutable parents
  still produce correctly attributed expressions and written effects, with
  neither symbolic-register ownership nor physical callback/write.
- Raw write callbacks see the new owner and old physical value. The argument
  is evaluated before dispatch. Callback changes to variables, symbolic owners
  or instruction metadata survive; physical storage still receives the captured
  value. `ArmContext::write_register` concretizes ownership after writing and
  therefore cannot implement this raw synchronization unchanged.
- A write callback failure keeps the installed owner and consumed IDs but
  publishes neither the outer written effect nor its attachments. Keep sticky
  suppression for the failed callback kind, with other kinds independent.
  Callback-created live registry entries survive according to their actual
  owners; expired and explicitly removed IDs are skipped.
- Written effects retain the original destination metadata and exact input
  node. Attachment uses current instruction address/text after callbacks,
  appends exact expression owners, retains duplicates and includes live
  callback-created higher IDs. The return can differ from the register owner.
  An already present vector tail remains the result when nothing new is eligible.
- Preserve callback mutations to expression taint. Creation does not recompute
  instruction taint. A later mutation through a returned expression must be
  visible through every vector slot sharing that owner. Full UTF-8 comments,
  including embedded NUL, are retained.

## Native evidence and risks

Two separate source-pinned observers check **784 scenarios**, ten identical
executions each. Their **1,010 recordable inputs** comprise 640 initial
scenarios, 144 supplemental scenarios, four valid transport variants and
222 malformed requests. Initial evidence remains byte-for-byte separate from
the supplement. The combined adapter replays all 794 initial recorded inputs
unchanged before the new inputs are frozen.

Independent checks perform **23,653 invariant assertions per pass** over
**8,274 semantic observation rows**, while **6,018 exact printer rows** retain
SMT, Python and pseudo-code output. Independently checked properties include
arithmetic, widths, ownership, publication stages, selected metadata, live-ID
ordering, taint and alias mutation. Full printer strings and unchecked fields
are frozen native regression evidence; they are not independently derived.
These finite witnesses are not a universal equivalence proof.

| Native family | Scenarios | Purpose |
| --- | ---: | --- |
| Register creation | 384 | Both CPUs, GPR/flag/zero/SIMD lanes, custom byte/word operands, source variables, widths, optimization and decoration metadata |
| Volatile creation | 64 | Scalar/512-bit/variable/reference/extension roots, auxiliary IDs, NUL comments and prior instruction entries |
| Concrete callbacks | 132 | Failure, nested creation, expired/removed IDs, live source mutation, owner replacement, safe prior-tail fallback and sticky suppression |
| Failure/logical witnesses | 28 | Missing engine, invalid/foreign parent, unsupported size, safe null error and logical root |
| Successive calls | 32 | Effect deduplication, prior metadata, owner replacement, concretization and registry removal |
| Public custom operands | 80 | ID-based flags, fixed offsets, canonical mutability and invalid/foreign own IDs with valid parents |
| Zero-width volatile roots | 32 | INTEGER, STRING, ARRAY and COMPOUND without new root restrictions |
| Metadata/taint/alias callbacks | 32 | Late metadata, independent taint, exact nested shared-owner mutation |

The analyzer's high-risk `string-offsets` sites in the combined adapter are
fixed tuple `.index` calls at lines 38/39, rather than slicing user strings.
Its `unordered-iteration` site at line 34 compares a key set; it does not
serialize hash order. Read these sites before porting and preserve strict
integer tokens (including accepted `-0`), key sets, Python duplicate-key
last-value behavior and malformed JSON rejection. The native output sorts
registry IDs explicitly and never exposes pointer addresses. Preserve
ADR-029's equivalent-key effect membership boundary without inventing native
allocator-dependent tie order.

The native source can dereference a null optimized root, and its attachment
helper uses undefined `back()` behavior when every new eligible expression
is removed and the instruction vector is empty. These invalid domains are
excluded; they must not become Rust panics. The null-error witness explicitly
disables AST optimizations before calling the native method. ID-counter
wraparound and arbitrary inconsistent private native state remain excluded.
Safe public custom-register metadata is covered separately and must not be
silently rejected as invalid merely because its own ID is foreign or absent.

## Retained validation and reproduction

All **32 retained adapters** freshly match all **40,479 cases** in native code
and rebuilt Rust. Workspace format, locked offline all-target check, Clippy
with warnings denied, **623 tests**, debug modules and release compilation pass.
The [current measured map](instruction-expression-planning/PORT_MAP.md) contains
32 unchanged ports and 40,479 cases. Its diff receipts are retained historical
receipts verified against byte-matched current ports; native/Rust replay is
fresh at this checkpoint. The bootstrap projection and receipt provenance
remain separate. No new bridge, Rust diff, gate or benchmark is claimed.

The [validation report](instruction-expression-planning/validation.json)
checks 2,400 prior files and three exact documentation before-images, including
existing dirty ADR-055/057/059 work and all old evidence, plus all 39 source-lock
entries. Production Rust, Cargo manifests/lockfile, native original sources,
earlier observers, recordings and generated wrappers remain unchanged.

Reproduce from the repository root using the retained isolated Python runtime:

```powershell
$exprPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$exprPythonRoot;$env:PATH"
python rust/instruction-expression-planning/build.py
python rust/instruction-expression-planning/build_supplement.py
python rust/instruction-expression-planning/verify.py
```

Verifier parts are `native`, `supplemental`, `workspace`, `retained`, `map` and
`report`. Builds precede DLL loading in separate processes. The verifier only
rebinds obsolete binary fingerprint assertions in process-local retained replay
modules; it preserves source assertions and expected behavior. Earlier verifiers
keep their historical preservation boundaries and must not be rewritten to
accept new documentation or this unit's later implementation.

## Approval boundary

Review and approve this one concrete unit before bridge generation or
production implementation, as required by rust-anything. Register/volatile
creation shares an attachment helper; memory creation and the wrapper dispatcher
remain together as a later unit. Segment address arithmetic, simplification
callbacks, other symbolic callbacks, callback-list/lifecycle mutation during
dispatch, ARM instruction execution/IR, solver and LLVM work are separate.
