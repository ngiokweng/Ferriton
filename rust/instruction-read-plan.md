# Instruction-aware ARM operand AST reads

ADR-058 proposes the next single implementation unit after ADR-057.
Claim `codex-instruction-read-plan-2026-11-23` characterizes the native
contract; production implementation awaits approval of this concrete plan.
The target remains the binding-free ARM32/AArch64 Rust library. The source
reference is `rust/oracle-native/triton-pinned`, commit
`0ff0315021c416995e169334b25eb84f818caaeb`.

## Scope and implementation order

Extend the existing `SymbolicRegistry`, `ArmContext` and scoped
`CallbackContext` with operand/memory AST reads and instruction-aware
register, immediate, memory and operand dispatch. Reuse `Instruction`,
`EffectSet`, `MemoryAccess`, `OperandWrapper`, graph factories, shared modes,
CPU state and callback suppression. Introduce no production crate,
dependency, alternate evaluator, parallel registry or unsafe ownership.

The [combined analyzer](instruction-read-planning/analysis-combined.json)
lists `instruction_read.py` as its first and only wave-zero unit, in package
`candidate`, using PyO3. It lists no kept or blocked units and no external
dependency in this adapter slice. Its apparent completeness applies only
to this thin characterization transport. The existing 31 adapter ports do
not represent all of Triton's public API or ARM instruction execution.

Within this one unit, implement in this dependency order:

1. Factor `SymbolicRegistry::memory_ast` into an ordinary one-read entry
   point and an already-read projection helper. The helper takes the
   **pre-callback address/size**, the **post-callback memory operand/LEA**,
   and the **already-read concrete value** separately. Preserve the existing
   public memory entry point and every old registry behavior. Resolve CPU
   GPR metadata without performing a second physical read.
2. Add callback-enabled Context memory AST construction. Check the symbolic
   engine first, save address/size, call existing mutable concrete memory
   reading once, then borrow the registry to construct the AST. Hold no
   registry or CPU borrow across a callback. Provide mutable direct-memory
   and mutable wrapper paths that expose native LEA/address mutation; an
   optional immutable convenience path must document its cloned operand.
3. Add instruction-aware register/immediate helpers. Construct the complete
   decorated node with the existing ADR-057 path, then insert its original
   operand metadata and exact node handle into the existing effect set.
   Count/carry reads stay on the non-instruction helper path.
4. Add instruction-aware memory helpers. Build the memory AST; insert the
   load using the operand's current metadata; then read valid segment,
   base and index registers in order, inserting each completed node before
   reading the next. Use CPU architecture validity, including skipping a
   foreign architecture's register ID. Preserve partial effects on errors.
5. Add direct and instruction-aware wrapper dispatch, and equivalent scoped
   callback-view entry points, using the same builders. The wrapper's active
   memory payload must remain mutable where its native mutation is exposed.
   Existing typed variants have no publicly constructible invalid tag.
6. After approval, copy the combined
   [candidate adapter](instruction-read-planning/candidate/instruction_read.py)
   to `rust/reference/instruction_read.py`, changing only its relative
   native-build path. Analyze and bridge that one unit as
   `rust/instruction-read-unit`. Record every
   [frozen input](instruction-read-planning/combined-inputs.jsonl) before
   production edits. Preserve all 1,303 frozen outputs, plus any additional
   generated characterization inputs, and do not rewrite generated wrappers.
   Port the bridge only in `src/port.rs`; production behavior belongs in
   the existing binding-free cores.
7. Add focused typed-core tests on both real CPUs, then run build, exact
   diff, bridge-inclusive bench, four shadow modes and gate. Rebuild and
   replay all 31 retained adapters, run the affected gates and locked offline
   workspace checks. Stop after this unit's implementation checkpoint.

The method names of new Rust overload equivalents can use explicit
`*_for_instruction`/reader names; existing public signatures and their
behavior must remain available. All new fallible paths return `Err` with
the native message. No source activation is part of this proposal.

## Observable rules that must survive the port

Read the [primary-source research](research/instruction-read-contracts.md)
and [source fingerprints](instruction-read-planning/source-inventory.json)
before editing covered functions. The highest-risk source sites are:

- `symbolicEngine.cpp:677,689`: direct/instruction wrapper dispatch.
- `symbolicEngine.cpp:851,960`: construct the complete AST before inserting
  immediate/register effects; copy the supplied alias/decorator metadata.
- `symbolicEngine.cpp:859`: save the old address/size **before** the concrete
  read. Byte/aligned symbolic lookup uses that saved address. Concrete
  fallback bytes can come from the refreshed address. Array selects use
  the operand's current LEA. A post-callback call to the old `memory_ast`
  would use the wrong address and repeat the physical read.
- `symbolicEngine.cpp:914,292`: publish the load before implicit reads;
  read segment, base and index in that order. A later failure retains the
  load, earlier reads and lazy registry/array effects. There is no rollback.
- `callbacks.cpp:220` and ARM32/AArch64 CPU scalar memory readers: complete
  LEA refresh while suppression is active. A failed refresh publishes no
  load and leaves both memory and register read kinds suppressed.
- `instruction.cpp:202,236,270` and existing `EffectSet::insert`: append
  pairs without clearing existing effects or changing unrelated instruction
  fields. Deduplicate only the same operand-ordering key and node identity.

A memory read does not initialize a missing LEA. Implicit reads do not
record scale/displacement immediates and do not skip a PC-relative base.
Decorator count/carry callbacks do not independently add instruction reads.
A valid ordinary ARM register in the memory segment field is read as an
implicit input; segment **address arithmetic** remains a separate contract.

Existing aligned, array and optimization rules remain authoritative. An
implicit callback can change an already-published load through retained
symbolic addresses even when it then throws. Constants already built from
physical bytes stay fixed. The same aligned AST can deduplicate repeated
loads; separate but equal ASTs remain distinct effects.

The initial identity fixtures observe node equality and effect counts.
The separate supplement also checks returned-node membership and six
preexisting effect/expression handles. It explicitly preserves ADR-029's
scope: native primary-key ordering is observable; allocator-dependent
iteration among pointer-tied nodes is not a portable order contract.
The supplement checks different-valued nodes under one operand key without
inventing a tie order.

The analyzer's high string-offset risk concerns tuple indexing in the Python
facade, not user-text character offsets. Match decoded enum strings exactly.
Its unordered-key risk is a key-set membership check, not output ordering.
Retain strict integer tokens, escaped-key equality, negative integer zero,
duplicate-key last-value behavior and the stable invalid-request response.
No Unicode normalization or numeric tolerance is approved.

## Native evidence and validation

The initial observer checks 1,012 scenarios: 96 scalar, 640 memory, 64
implicit-input, 112 callback, 28 boundary/error, 24 identity, 24 wrapping and
24 live-index scenarios. Four alternate valid JSON encodings and 115 malformed
requests bring its frozen corpus to 1,131 inputs. Every request runs ten times
identically; an independent integer/effect model checks 5,399 semantic rows
per pass and retains 2,958 exact printer rows across all three representations.

A separately built observer preserves that initial source, binary and
recording. Its 112 additional native witnesses cover mixed old symbolic/new
concrete memory, preserved prepopulated instructions and exact node membership,
foreign implicit IDs, and LEA-refresh failures. Sixty malformed inputs bring
the supplement to 172 inputs. Every new request also repeats ten times;
864 additional semantic rows and 408 printer rows are checked per pass.
The combined facade preserves all initial 1,131 results exactly.

Together there are **1,124 native scenarios**, **4 valid transport variants**
and **175 malformed requests**: **1,303 frozen recordable inputs**, with
**6,263 independently checked semantic rows** and **3,366 exact printer rows**
per pass. Printer strings are frozen native observations; the independent
Python model does not duplicate the existing three-printer implementation.
A default Immediate is a valid one-bit zero despite its zero byte size;
it must not be mistaken for an invalid-width error. Fabricated wrapper tags
are outside the typed native input domain.

The [validation report](instruction-read-planning/validation.json) records
fresh workspace and retained native/Rust results. All 38,965 retained cases
pass in both runtimes across the 31 existing bridges. Workspace formatting,
locked offline check, Clippy with warnings denied, all 614 tests, debug
module builds and release compilation pass. The
[measured map](instruction-read-planning/PORT_MAP.md) remains adapter coverage.
Its isolated manifest copies omit diff-history receipts, so its Last diff
column says `not run`; the fresh exact native/Rust replay evidence is in
`retained-results.json`. No historical diff result is rewritten.
The baseline preserves 2,284 prior files and three exact documentation
before-images, including the preexisting dirty ADR-055/057 work, plus all
39 source-lock entries. Production Rust, Cargo manifests, old adapters,
generated wrappers, frozen plans and the sibling Triton checkout are unchanged.
No new Rust bridge, diff, gate or benchmark is claimed at this planning stage.

Use the isolated Python 3.14.6 environment; the system Python 3.12 differs
on retained exception messages. The native observers have already been built
and fingerprinted. Reproduce from the repository root:

```powershell
$readPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$readPythonRoot;$env:PATH"
python rust/instruction-read-planning/verify.py
```

The verifier also accepts `native`, `supplemental`, `workspace`, `retained`
and `report` separately. Builds precede DLL loading in separate processes.
`build.py` and `build_supplement.py` compile the respective observers; rebuilding
can change binary fingerprints and must not silently replace frozen evidence.
Relocated reference copies recover historical LF/CRLF recording distinctions.
Old binary assertions are rebound only in process-local historical replay
modules after the source pin and current DLL are verified. No source assertion
or expected output is removed.

## Boundaries and next checkpoint

This unit records operand AST reads and instruction input effects. It does
not implement ARM instruction execution/IR, expression-creation/write-effect
overloads, segment address addition, symbolic-operation callbacks,
simplification, callback-list/lifecycle mutation during dispatch, or new
solver/LLVM capabilities. Existing node factories and earlier decorator
contracts remain dependencies rather than new implementations.

The no-LEA segment-read witnesses do not approve segment LEA arithmetic.
Invalid native enum casts and mutation through fabricated private wrapper
tags remain excluded. Existing single-threaded callback ownership is retained.
Solver and LLVM decisions remain open for the overall migration.

Review and approve this one implementation unit before bridge generation or
production edits, as required by rust-anything's plan checkpoint.
