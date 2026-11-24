# ADR-077 instruction memory allocation checkpoint

The user approved the [ADR-076 plan](../memory-allocation-plan.md). Claim
`codex-memory-allocation-2026-11-24` completes this one bounded unit.
[Validation](../memory-allocation-integration/validation.json) |
[Preservation audit](../memory-allocation-integration/AUDIT.md) |
[Measured adapter map](../memory-allocation-integration/PORT_MAP.md).

## Production behavior

`ArmContext::create_memory_expression`, its scoped CallbackContext entry and
the memory route of `create_expression` now use staged callback-aware
allocation. Aligned allocation and installation precede the attachment-start
reset, excluding nested IDs from that phase's outer sweep. Bytes allocate
in descending order; lazy ARRAY and STORE allocations dispatch callbacks.
The existing aligned-cache insertion preserves supplied operands, including
zero size; raw SET validation retains the native error timing and prior effects.
The shared pure `SymbolicRegistry::instruction_store_index` helper preserves
LEA evaluation, GPR-width offsets and the zero-LEA optimization shortcut
before width validation. Callback-free registry and seeding paths stay separate.

After successful byte installation, valid segment/base/index reads precede
the original-node store effect and one captured raw physical SET. This SET
keeps symbolic ownership. The final allocation uses the then-current original
node; live-ID attachment preserves duplicates, current instruction metadata
and the actual vector-tail return. Consumed IDs, successful prefixes and
concrete callback suppression survive failures. No interior borrow spans a
callback. Previous byte-expression, extracted-node and array-cell ownership
follow their observable native lifetimes.

Production dependencies are unchanged. The new PyO3 package is a verification
adapter over binding-free Rust cores. Original Python/source bindings have
not been activated.

## Evidence and limits

- Exact diff: 5,443/5,443, including all 5,232 frozen planning inputs and
  211 generated edge cases. The original recording and generated files retain
  their bytes. No known-difference waiver or tolerance change is used.
- Source-aware gate: 12/12; four shadow modes each replay all 5,443 cases
  with zero mismatches, including an explicit per-unit original override.
- Native model: all 5,443 cases replay freshly; 5,120 frozen scenarios each
  repeat ten times, with 2,560 direct/wrapper pairs, 129,168 explicit assertions
  over 375,744 observation rows per pass. Only explicit assertions are
  independently derived; unchecked fields remain exact regression evidence.
- Seven binding-free integration tests cover scoped direct/wrapper dispatch,
  engine precedence, wrapping addresses, aligned nested-ID exclusion,
  duplicate attachments and actual-tail returns, byte/array failure prefixes,
  consumed IDs, raw write capture/suppression and previous-expression lifetime.
  Three verification-crate tests cover transport, aligned nesting and lifetimes.
- [Focused lifetime witnesses](../memory-allocation-integration/lifetime/CONTRACT.md)
  cover both architectures, direct/wrapper calls, optimization off/on and
  extracted `tmp`/array `cell`: 16 scenarios, 160 fresh native comparisons,
  244 independently derived complete-row assertions and 1,580 scalar fields
  per pass. Rust matches every frozen row using public binding-free APIs.
  The array witness observes replacement-child callbacks and the next root;
  it does not distinguish equivalent owners in the callback-free gap.
- All 40 retained adapters rebuild and freshly match 54,210 native/Rust cases.
  The isolated measured map has 41 adapters and 59,653 cases with unchanged
  recording source pins. Workspace fmt, locked offline all-target check,
  warnings-denied Clippy, 722 tests, debug and release builds pass.
- Fixture benchmark: 487.22 us native versus 280.70 us Rust, 1.74x including the bridge. This measures fixture calls including serialization and bridge
  costs; it does not measure ARM execution or whole-application speed.

The 64 array `write_failure` cases include a retry after the bounded operation
has already failed. Native automatic array concretization on that retry is
outside ADR-076. The verification fixture reproduces this tail using the
existing raw scoped writer, callback-aware allocator and registry installation
primitives. Production automatic concretization remains callback-free and
has not been migrated by this unit. Matching the complete fixture observations
does not extend the production-equivalence claim to that operation.

Caller-held conflicting Rust borrows return explicit errors; no native borrow
compatibility is claimed. Finite witnesses do not establish complete API or
application equivalence. Callback-list/mode/Context lifecycle mutation, other
concretization allocations, BasicBlock simplification, segment arithmetic,
ARM execution/IR, solver and LLVM remain separate. Prior exclusions for native
allocation failure, ID wraparound, unsupported forged metadata, inconsistent
private state, invalidated raw references, cyclic graphs and unbounded
recursion remain in force.

## Preservation and reproduction

The 4,393-file initial boundary is preserved as 4,386 unchanged files and
seven exact approved before-images. Frozen planning, previous evidence,
source locks, generated bindings and recordings are unchanged. Cargo adds
only the new verification package. The verifier checks all 39 source-lock
entries, 51 researched native sources, pinned checkout, observer/dependency
DLL identities and the retained source-aware gate executable.

Use the isolated Python runtime and separate processes for native build and
DLL-loading phases. Native fixtures already exist; rebuilding is optional
and produces source/binary identities that must match retained provenance.

```powershell
$allocationPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$allocationPythonRoot;$env:PATH"
python rust/memory-allocation-unit/verify.py
```

Phases are `workspace`, `retained`, `unit`, `bench` and `report`. Historical
verifiers keep their original preservation boundaries; use this checkpoint's
verifier. The workspace lockfile is checked with locked offline Cargo commands;
the unit gate's local-lockfile advisory refers to its absent standalone lock.
Implementation receipts may be refreshed; frozen planning, recordings and
lifetime witnesses reject byte changes. validation.json seals current sources,
tests, documentation, receipts and the patch against approved before-images.

Stop at this completed implementation checkpoint. No subsequent unit has
started; no original source binding is activated.
