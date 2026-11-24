# Instruction-associated register and volatile expression creation

Claim `codex-instruction-expression-2026-11-23` implements the approved
[ADR-060 plan](../instruction-expression-plan.md) under ADR-061. Production
extends the existing binding-free registry and ARM Context. This crate is a
PyO3 characterization bridge; production does not depend on it.

`SymbolicRegistry::{create_register_expression, create_volatile_expression}`
reuse the current graph, weak expression registry and instruction effects.
`attach_instruction_expressions` visits live registered IDs in increasing
order and returns the instruction vector's actual final shared owner.
Optimized extension roots retain auxiliary expressions. Volatile creation
also accepts logical roots and non-null zero-width metadata, array and compound roots.

Register assignment uses canonical parent metadata, CPU-ID flag classification
and the native fixed byte/word insertion rules. Large assignments zero-extend
from the input node width; symbolization continues preserving parent bits.
The written effect retains the original operand and exact input node.

`ArmContext` and its scoped callback view expose creation through
`InstructionHandle`, an `Rc<RefCell<Instruction>>`. Register creation captures
the starting ID before parent-read callbacks, installs the parent owner before
raw write callbacks, and publishes the effect and attachments only after a
successful physical write. No instruction, registry, CPU or AST borrow crosses
callback dispatch. Callbacks can replace/remove the owner, allocate expressions,
change live variables, mutate metadata or taint, and append to the same instruction.
The outer write uses its previously evaluated value. Late attachment preserves
current instruction metadata, exact shared aliases and duplicate vector slots.
Callback failures retain native partial state and sticky per-kind suppression.

Conflicting caller-held instruction borrows and an empty attachment tail return
explicit Rust errors. Native optimized-null dereferences and empty-vector
`back()` undefined behavior are excluded from equivalence. ID-counter wraparound,
inconsistent private state and native pointer tie order remain excluded.

The sealed [recording receipt](../instruction-expression-integration/recording.json)
contains 1,221 native cases recorded before production edits, including all
1,010 frozen inputs. The combined adapter differs from its frozen candidate only
in its repository-relative planning path. Generated bindings and wrappers remain
tool-owned and byte-matched. No expected output or prior verifier was changed.

All 1,221 new recorded cases match exactly, including all 1,010 frozen inputs.
Both unchanged observers reproduce 784 scenarios ten times each. Independent
models check 23,653 invariant assertions over 8,274 semantic observation rows
per pass; 6,018 three-printer rows retain exact native output. Each of four
shadow modes matches all 1,221 calls with zero mismatches. The new and all 32
retained gates pass 12/12. All 40,479 retained cases freshly match native code
and rebuilt Rust. The measured map contains 33 adapters and 41,700 exact cases.
Workspace formatting, locked offline all-target check, Clippy with warnings
denied, 635 tests, debug modules and release compilation pass.

The bridge-inclusive fixture benchmark is 139.22 us native versus 16.96 us Rust, 8.21x.
It measures serialized characterization calls, including transport and printing;
it does not measure ARM instruction execution or general application speed.
Tool verdict: Ship it: every function is faster in Rust, call included.

Verification receipts and measurements are assembled in
[validation.json](validation.json) and the
[preservation audit](../instruction-expression-integration/AUDIT.md).

Reproduce from the repository root:

```powershell
$exprPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$exprPythonRoot;$env:PATH"
python rust/instruction-expression-unit/verify.py
```

Parts are `workspace`, `retained`, `unit`, `gates`, `bench` and `report`.
The verifier checks the current preservation boundary before each part. Older
verifiers retain their historical boundaries; do not rewrite or directly run
their full preservation checks against this later implementation.

Stop at this unit's implementation checkpoint. Source activation, memory
expression creation/wrapper dispatch, segment arithmetic, simplification/other
symbolic callbacks, callback-list/lifecycle changes during dispatch, ARM
instruction execution/IR, solver and LLVM work remain outside this unit.
