# ARM Context LEA and memory-read callback refresh

ADR-055 implements the approved [ADR-054 plan](../context-lea-plan.md) on the
existing binding-free Context and symbolic registry. The PyO3 crate is a
characterization observer; the production APIs remain in
`ferriton-arm-context-core` and `ferriton-ast-foundation-core`.

`ArmContext::init_lea_ast` preserves native Context ignoring its accepted
`force` argument. `init_lea_ast_engine` exposes the explicit engine flag;
false retains a nonzero concrete address while replacing the LEA.
`SymbolicRegistry::init_lea_ast` uses the native true default. The common
builder supports PC-relative bases, subtracted indexes and the empty-memory
guard. Each register's concrete callback and AST construction finish before
the next operand is read.

`read_memory_with_lea(&mut MemoryAccess, callbacks)` refreshes an existing
LEA after each successful memory-read hook, before the next hook and the
physical read. It publishes operand changes to its caller. The existing
immutable `read_memory` shares that path using an operand clone. The scoped
callback view exposes initialization and mutable reads through the owner.
Callback or refresh failures retain the native suppression flags and the
old operand. Retained constant graphs keep their values; symbolic variables
continue updating retained references after register concretization.

The 471 cases were recorded from pinned Triton before production edits,
including all 260 frozen inputs. They compare exact ordered observations,
errors, register-read order, retained nodes and concrete addresses on both
ARM CPUs. Three binding-free integration tests also exercise those CPUs;
the observer tests strict integer tokens and duplicate JSON keys.

[Validation](validation.json) contains native/Rust counts, four shadow modes,
the new gate, all retained gates and workspace checks. The retained 29
adapters have 33,577 original cases. The [current measured map](../context-lea-integration/PORT_MAP.md)
covers all thirty adapters and 34,048 cases. These are characterization
adapters, not a complete port of Triton's public API.

The benchmark measures an entire recorded observer call through Python,
JSON and a fresh fixture, including the bridge. It does not measure typed
LEA construction alone or ARM instruction execution. Exact timings and the
speedup are retained in [bench.json](../context-lea-integration/bench.json).

From an x64 Visual Studio developer PowerShell, first follow the
[native rebuild instructions](../context-lea-plan.md#evidence-and-reproduction)
if the ignored runtime and oracle are absent. Then run:

```powershell
python rust/context-lea-integration/prepare_tool.py
$leaPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$leaPythonRoot;$env:PATH"
python rust/context-lea-unit/verify.py
```

The verifier also accepts `retained`, `unit`, `gates`, `workspace` and
`report` to run individual parts. `report` requires the other parts'
evidence. Python 3.14 preserves the original invalid-hex error messages.
The [audit](../context-lea-integration/README.md) explains tool rebuilding,
historical source relocation and preservation checks.

Decoded decorators and segments, other symbolic-operation callbacks,
simplification, callback-list/lifecycle mutation during dispatch and ARM
instruction execution remain separate contracts. The sibling Triton and
all frozen planning artifacts and historical recordings remain untouched.
