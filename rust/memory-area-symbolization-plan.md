# Callback-aware memory-area symbolization

Claim `codex-memory-area-symbolization-plan-2026-11-24` prepares ADR-074 after
the ADR-073 direct single-access implementation. This is a concrete native
planning checkpoint; bridge generation and production implementation follow
approval of this one unit.

## Proposed unit

Add `ArmContext::symbolize_memory_area(address: u64, size: usize)` and the
matching scoped `CallbackContext` API, both returning `Result<(), String>`.
Check symbolic-engine availability before the zero-length no-op. Iterate
ascending offsets, create a fresh one-byte `MemoryAccess`, and call the
existing callback-aware direct `symbolize_memory` with an empty alias.
Discard each returned variable before the next iteration. Use u64 wrapping
address arithmetic on both ARM32 and AArch64.

Reuse current production crates and the ADR-073 direct operation; no new
production dependency or registry allocator is needed. Preserve the existing
callback-free registry and seeding APIs. Do not return or retain a collection
of per-byte variables: that changes their observable weak lifetime.

The unit adds no instruction effects or attachment sweep. Other instruction
and concretization allocation hooks, callback-list/mode/Context lifecycle
mutation, BasicBlock simplification, segment arithmetic, ARM execution/IR,
solver and LLVM remain separate units.

## Analysis, risks and order

The [frozen rust-anything analysis](memory-area-symbolization-planning/analysis.json)
contains one package, `adapter` (order 1), and one ready wave-0 PyO3 unit,
`memory_area_symbolization.py`, the sole `start_here` candidate. There are no
kept or blocked units and no dependency with missing or unknown Rust fit in
this adapter. This classification covers characterization transport, not
the whole Triton library or its remaining migration work.

Read the [primary-source research](research/memory-area-symbolization-contracts.md)
and adapter risks at `memory-area-symbolization-planning/adapter/memory_area_symbolization.py:31-44`
before implementation. The string-offset warnings are tuple selector lookup,
not Unicode slicing. The unordered-iteration warning concerns exact decoded
key-set comparison; output row order is observable. Preserve Python's last
value for duplicate decoded keys, escaped keys/selectors, strict integer flag
tokens and exact invalid-request output. Boolean and floating-point flags
are rejected. There are no regular expressions or application text patterns.

The direct single-access operation is already implemented under ADR-073.
The area wrapper comes next; it must reuse that operation before any remaining
implicit allocation path is changed. There is no speed objective for this
planning checkpoint and no batching opportunity across observable callbacks.

## Source-derived operation

The pinned native commit is `0ff0315021c416995e169334b25eb84f818caaeb`.
`context/context.cpp:731-733` checks symbolic-engine availability, then
`engines/symbolic/symbolicEngine.cpp:575-578` loops ascending offsets and
calls the direct overload. The native Python binding exposes only the
single-access overload; the new C++ observer calls the actual area API.

1. Reject an unavailable symbolic engine before testing the range length.
   A valid zero-length call allocates nothing and dispatches no callbacks.
2. Construct a new undecorated byte operand at `address.wrapping_add(offset)`.
   The original range address and size remain loop inputs, regardless of
   changes a GET callback makes to that iteration's operand.
3. Complete that byte's direct operation: callback-aware GET, immediate weak
   variable publication, captured value validation, captured raw SET,
   optional aligned expression, optional lazy array and byte expression.
   Every variable initially has the original byte address, 8-bit width and
   empty alias. A retargeted GET can supply a different byte; expanding its
   read can fail value validation after variable-ID consumption, before SET.
4. Release the returned variable at the end of this iteration. If a symbolic
   callback replaced its only AST roots, it must already be absent when the
   next byte's GET callback inspects the registry. Aligned and byte roots
   simplify independently and can give different retention outcomes.
5. Stop at the first error with no rollback. Preserve completed byte owners,
   nested range effects, independently consumed variable/expression IDs and
   concrete callback suppression. Symbolic callbacks remain reentrant. Do
   not hold interior state borrows across user callbacks.

Do not introduce eager width or array-sort validation. A symbolic replacement
can install a scalar in the current array slot successfully, then cause the
next byte's STORE construction to fail. With an absent array, replacing the
lazy ARRAY can fail during that same byte. Prefix state, IDs and failure timing
are part of the contract. Keep the direct operation's raw captured write
even if a SET callback changes its variable's logical value.

## Frozen evidence and limits

The [native receipt](memory-area-symbolization-planning/native-results.json)
freezes 2,626 scenarios with one baseline and ten fresh comparisons each:
26,260 deterministic comparisons plus 2,626 baseline native calls. Four valid
JSON variants and 99 malformed requests produce 2,729 frozen future bridge
inputs. The finite model checks 323,682 explicit assertions over 392,802
observation rows per pass.

The plain matrix covers both ARM targets, zero/one/three/eight/65-byte areas,
bitvector/aligned/array/combined storage, optimized/unoptimized ASTs, absent
or prior byte owners, and normal or wrapping u64 addresses. A 65-byte area
demonstrates per-byte processing beyond the direct operation's 64-byte operand
limit; it is not evidence for every possible area size. Two unconfigured
Context cases establish the engine-error precedence for empty and nonempty
areas.

The three-byte matrix targets first, middle and last bytes with GET/SET/
symbolic failures; constant, wrong-width and null replacements; nested range
calls from all three callback kinds; mutable read retargeting/expansion; and
retained variable-value mutation during raw SET. It records callback order,
partial memory owners, independent next-ID counters, retry suppression,
physical bytes and weak memberships. No float tolerance or behavior waiver
is introduced.

An [additional lifetime validator](memory-area-symbolization-planning/lifetime-results.json)
checks 640 independently derived assertions across 192 already frozen
non-array replacement scenarios. It verifies variable retention/expiry at
the next GET, after the range returns, and after fixture-held values release.
It adds no new requests or native runs and does not modify the frozen model.

Only explicit assertions are independently derived. Unchecked AST visits,
owner roots and weak memberships remain exact native regression evidence.
Registry memberships are sorted for observation; range, callback and trace
order remain exact. Inherited ONLY_ON_SYMBOLIZED filtering, actual LEA
refresh and callback-selected array index widths retain ADR-073's evidence;
the new area matrix does not independently repeat every intra-byte case.
The corpus does not exercise mutation of a later byte's concrete value by
an earlier callback; add a binding-free implementation test for that loop
dependency using the existing direct operation. Finite witnesses do not
establish complete public API or application equivalence.

## Implementation and verification after approval

1. Copy the frozen adapter into a reference, changing only its DLL path.
   Analyze and bridge this single unit. Record all 2,729 frozen inputs before
   production edits; preserve all observer and model sources exactly.
2. Add the Context and scoped area methods as a short ascending wrapper
   around the current callback-aware direct operation. Do not use the
   callback-free registry area loop or retain per-iteration variable handles.
3. Add binding-free tests for empty/unconfigured Contexts, 65-byte and
   wrapping ranges, fresh operands after retargeting, later-byte reads after
   earlier callback mutations, prefix effects on first/middle/last failures,
   retry suppression, nested scoped range calls, empty aliases and immediate
   weak expiry. Preserve explicit Rust borrow-conflict errors separately
   from native-equivalence claims.
4. Build and require an exact diff for every recorded case. Benchmark with
   bridge overhead included, replay four shadow modes and pass every gate
   check. Replay all 39 retained adapters, run locked workspace checks,
   update the measured map and stop after this one unit. Report fixture
   timing as fixture timing, without ARM execution or application speed claims.

## Preservation and reproduction

The initial 4,149-file dirty boundary is preserved through 4,146 unchanged
files and three exact documentation before-images. Production Rust, Cargo
files, prior plans, recordings, generated bindings, historical verifiers and
existing dirty work remain unchanged. The verifier checks all 39 source-lock
entries, the researched-source inventory, pinned checkout and dependency DLL
identities. Historical validation reports keep their original document hashes
and are not resealed.

All 39 retained adapters are rebuilt and freshly replayed against native
code and Rust: 51,270 exact cases in each. The isolated
[measured map](memory-area-symbolization-planning/PORT_MAP.md) preserves every
recording source pin. Workspace format, locked offline all-target check,
warnings-denied Clippy, 703 tests and release compilation pass. This plan
claims no new Rust bridge, diff, gate, shadow, benchmark or source activation.

Reproduce from the repository root, keeping build and DLL-loaded phases in
separate processes:

```powershell
python rust/memory-area-symbolization-planning/build.py
$areaPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$areaPythonRoot;$env:PATH"
python rust/memory-area-symbolization-planning/verify.py
```

Verification phases are `native`, `lifetime`, `workspace`, `retained`, `map`
and `report`. Evidence is written once; later runs reject changed bytes.
The [validation report](memory-area-symbolization-planning/validation.json)
seals the plan, research, current documentation, verification sources and
measured receipts.

## Approval checkpoint

Approve this bounded area unit before bridge generation or production
implementation. Keep the preceding exclusions for native allocation failure,
ID-counter wraparound, unsupported forged metadata, inconsistent private
state, invalidated raw references, cyclic graphs and unbounded recursion.
Existing Rust borrow conflicts remain explicit errors. No original source
binding is activated by this plan or the proposed verification bridge.
