# ADR-079 memory concretization checkpoint

The user approved the [ADR-078 plan](../memory-concretization-plan.md).
Claim `codex-memory-concretization-2026-11-24` completes this single unit.
[Validation](../memory-concretization-integration/validation.json) |
[Preservation audit](../memory-concretization-integration/AUDIT.md) |
[Measured map](../memory-concretization-integration/PORT_MAP.md).

## Production behavior

Context's existing explicit/scoped memory concretization and the automatic
tail of byte/access/area writes now allocate lazy ARRAY and `Concretization`
STORE expressions through the staged callback-aware allocator. Numeric STORE
indices follow the current array's index width. Array install and origin
publication precede byte-owner erasure. Scalar replacements, nested state,
consumed IDs, failure prefixes and sticky GET/SET suppression retain native
ordering. The complete physical write pass still precedes synchronization.
Disabling outer SET callbacks still permits GET and symbolic sync callbacks.

A private captured-address reader shares GET dispatch and LEA refresh with
the existing access reader, then reads the original physical byte. Temporary
operand address/size edits do not redirect concretization. Existing unrelated
public access reads keep their behavior. The original STORE local retains its
captured prior array across replacement callbacks and expires at the byte
boundary. There is no instruction attachment or ONLY_ON_SYMBOLIZED filter.

The registry exposes its existing erase-only operation for the staged owner
to call after allocation. Callback-free registry and explicit seeding paths
remain available. No production dependency was added. The new PyO3 package
is a verification adapter over the binding-free cores; no original source
binding has been activated.

## Evidence and limits

- Exact diff: 7,461/7,461, including all 7,250 immutable planning inputs and
  211 generated edge cases. Source-aware gate: 12/12. All four generated
  shadow modes replay every case without mismatches, including a verified
  per-unit original override.
- Native observer: 7,136 scenarios, ten deterministic comparisons each,
  1,232 vector/pointer pairs, 155,304 explicit independent assertions over
  243,404 rows per pass. Unchecked graph visits/states remain native regression
  evidence. Vector/pointer selectors compare native overloads against one
  Rust byte-slice method. The fixture's sole possible aligned key is observed
  with the public cache-aware reader and seed-root identity.
- Focused lifetime matrix: 48 native scenarios, 480 comparisons, 520 independently
  derived complete-row assertions and 3,584 scalar fields per pass. Rust
  matches every frozen row. This covers captured STORE/array/variable retention,
  byte-owner erasure, expiry before the next byte/return, and a reachable-chain
  control. Equivalent owners in callback-free gaps are not distinguished.
- Seven new binding-free integration tests, the full-row lifetime test and
  two bridge tests pass. All 41 retained adapters rebuild and freshly match
  59,653 native/Rust cases. The measured map has 42 adapters and 67,114 cases
  with unchanged recording source pins. Workspace fmt, locked offline all-target
  check, warnings-denied Clippy, 732 tests, debug and release builds pass.
- Bridge-inclusive fixture benchmark: 435.74 us native versus 326.85 us Rust,
  1.33x. Measurements are in [bench.json](../memory-concretization-integration/bench.json). It measures
  fixture serialization and bridge costs, not ARM execution or application speed.

No known-difference waiver or tolerance change is used. Caller-held conflicting
Rust borrows retain explicit errors, outside native borrow-equivalence claims.
Finite witnesses do not establish complete API/application equivalence.
SET const-operand mutation, callback-list/mode/Context lifecycle mutation,
register and concretize-all API migration, BasicBlock simplification, segment
arithmetic, ARM execution/IR, solver and LLVM remain separate. Existing native
allocation-failure, ID-wraparound, unsupported-forged-metadata, inconsistent
private-state, invalidated-reference, cyclic-graph and unbounded-recursion
exclusions remain in force.

## Preservation and reproduction

The initial 4,574-file dirty boundary is preserved through 4,567 unchanged
files and seven exact approved before-images. Frozen planning, historical
evidence, generated wrappers, source pins and recordings remain unchanged.
Cargo adds only this verification package; production dependencies are
unchanged. The verifier checks all 39 source-lock entries, 51 researched
native sources, pinned checkout, observer/dependency identities and the
retained source-aware gate executable. Historical reports are not resealed.

Use the isolated runtime and separate processes for native builds and DLL loads:

```powershell
$concretizationPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$concretizationPythonRoot;$env:PATH"
python rust/memory-concretization-unit/verify.py
```

Phases: `workspace`, `retained`, `unit`, `bench`, `report`. Use this checkpoint's
verifier; old verifiers retain their original preservation boundaries. Unit
receipts may be refreshed, while recordings, generated files, frozen plans
and lifetime evidence reject byte changes. The workspace lock is validated
with locked offline commands; the gate's standalone-lock advisory refers to
the absent local unit lockfile.

Stop at this implementation checkpoint. No next unit or source activation
has been started.
