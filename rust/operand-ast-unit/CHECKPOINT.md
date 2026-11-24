# Decorated ARM operand AST implementation

ADR-057 implements the user-approved [ADR-056 unit](../operand-ast-plan.md).
The existing binding-free `SymbolicRegistry` and `ArmContext` construct
decorated register and immediate ASTs using the existing graph factories,
shared operand metadata and callback state. The Python/PyO3 adapter is only
a characterization transport. No production crate or dependency is added.

`SymbolicRegistry::register_ast_from_value` remains an explicitly undecorated
source projection. `decorate_register_ast_with_reader` applies extension,
shift or vector extraction in that precedence order. Its extra-reader
closure resolves canonical register IDs after the source is constructed.
`immediate_ast` and `immediate_ast_with_reader` apply only shift metadata.
`ArmContext::{register_ast, immediate_ast}` and the scoped callback view
finish each callback/read/source projection before any count or carry read,
without retaining a registry borrow across reentry.

Register counts use their low byte and retain native width errors. RRX
performs a separate ARM32 carry read; AArch64 preserves its invalid-register
failure. ROR freezes the evaluated count unless the existing symbolic
rotation mode expands it. Extension consumes the stored extension amount.
Vector extraction uses the native arrangement-size table, including 1Q=8
bytes, and wrapping unsigned index arithmetic. The existing Context and
registry LEA entry points reuse this path and publish their new node and
address only after success. Concrete read failures retain the native error
name rather than exposing the trait implementation's internal ID lookup.

[Validation](validation.json) records the measured checkpoint:

- All 4,917 cases were recorded before production edits and match exactly.
  The original 4,744 native scenarios and four valid transport variations,
  plus 169 malformed requests, repeat ten times identically. Independent
  integer/state expectations check 6,933 semantic rows per pass; 13,656
  exact printer rows preserve all three representations.
- The new gate passes all twelve checks. Four shadow modes each match all
  4,917 calls; the shadow comparison reports zero mismatches.
- All thirty retained adapters freshly match all 34,048 cases in native
  and Rust. Workspace formatting, locked offline check, Clippy with warnings
  denied, 614 tests, debug module builds and release compilation pass.
- Seven new typed Context tests and one direct-registry test exercise both
  actual CPUs, callback ownership changes, reentry/failure suppression,
  frozen/live rotation counts, aliases, carry, precedence, vector sizes and
  failed LEA publication. Two observer tests cover strict JSON tokens and
  the reachable RRX_REG error.

The [benchmark](../operand-ast-integration/bench.json) measures Python,
JSON, fixture setup, printing and the bridge. Its numbers do not measure
typed AST construction alone or ARM instruction execution.
The [preservation audit](../operand-ast-integration/AUDIT.md) explains the
baseline, unchanged recordings, scoped gate tool and relocated references.

Use the retained isolated Python 3.14.6 runtime; the system Python 3.12 has
different retained `fromhex` exception text. From the repository root:

```powershell
$operandPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$operandPythonRoot;$env:PATH"
python rust/operand-ast-unit/verify.py
```

The verifier supports `workspace`, `retained`, `unit`, `gates`, `bench` and
`report` separately. Full verification runs these as sequential child
processes, so loaded Windows DLLs cannot prevent later relinking. Historical
verifiers retain their old preservation boundaries; use this implementation
verifier for ADR-057. `start.py` is the one-time pre-implementation archive
and must not be rerun to replace that baseline.

Stop at this unit checkpoint before starting another unit. Segment addition,
instruction read-effect overloads, other symbolic-operation callbacks,
simplification, callback-list/lifecycle mutation and instruction execution
remain separate contracts. Invalid enum casts and consuming metadata after
catching a failed property setter remain outside this bounded domain.
Solver and LLVM capabilities remain open decisions for the overall port.
