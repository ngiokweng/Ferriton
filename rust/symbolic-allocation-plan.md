# Automatic symbolic-expression allocation and volatile attachment

Claim `codex-symbolic-allocation-plan-2026-11-23` prepares the next bounded
unit after ADR-065. This is a concrete planning checkpoint; production bridge
generation and Rust edits await user approval.

## Proposed unit and boundary

Add callback-aware staging to the existing binding-free symbolic registry for
the public `Context::newSymbolicExpression` path and the
`createSymbolicVolatileExpression` instruction path. Preserve the existing
callback-free seed operation and all implicit register, byte/array memory,
aligned, concretization and automatic semantic creation paths for a later
unit. Solver, LLVM, BasicBlock and ARM instruction execution remain separate.

No new production crate or unsafe code is required. The implementation reuses
the existing AST graph, weak expression registry, scoped callback view,
`InstructionHandle` and live-ID attachment helper. A generated PyO3 bridge is
verification infrastructure only.

## Dependency and risk handling

The adapter analysis is frozen at
[symbolic-allocation-planning/analysis.json](symbolic-allocation-planning/analysis.json).
It contains one ready Python unit, no kept or blocked units, and no external
dependencies. The adapter risks are transport-level only: preserve UTF-8 JSON
keys and output, validate exact key sets independently of order, reject
boolean/float selectors, and keep transport rejection separate from native
errors. The primary-source contract and Rust borrow hazards are recorded in
[research/symbolic-allocation-contracts.md](research/symbolic-allocation-contracts.md).

## Implementation order after approval

1. Copy the frozen adapter to `rust/reference/symbolic_allocation.py`, changing
   only its native DLL path. Generate a PyO3 bridge for
   `symbolic_allocation.py` and record the frozen inputs before production
   edits.
2. Split registry allocation into prepare, callback-safe simplify, and publish
   stages. Preserve the optimization extension recursion, child Reference
   rewrite, ID reservation before simplification, weak publication after
   success, nested monotonic IDs, lookup errors and consumed IDs on failure.
3. Expose the staged path through the generic Context constructor and the
   instruction volatile constructor. Release all registry, AST, Context and
   instruction borrows before arbitrary callbacks; reacquire them only for
   publication and attachment. Keep instruction sweeps ascending, inclusive
   of nested live IDs, duplicate where native calls duplicate, and return the
   actual vector tail.
4. Add typed Rust tests for plain, nested, reserved-ID lookup, callback
   failure, AST optimization extension, missing symbolic engine, null root,
   pre-existing instruction expressions, current metadata write-back and
   repeated nested attachments. Run build, exact diff, benchmark, shadow modes
   and gate, then replay retained adapters and update the map.

## Frozen native evidence

The source-pinned observer covers both ARM architectures, both public paths,
nine allocation/callback modes, and pre-existing instruction state. It repeats
72 valid scenarios ten times and checks 42 malformed transport requests. The
independent corpus checks ID monotonicity, callback order, publication versus
reservation, extension traversal, partial failures, live weak owners and
instruction attachment order. Full native rows, including expression
metadata, remain frozen regression evidence.

Reproduce from the repository root using the retained isolated Python 3.14.6
runtime:

```powershell
python rust/symbolic-allocation-planning/build.py
& rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe rust/symbolic-allocation-planning/verify.py
```

The planning boundary archives the current documentation and hashes existing
files without changing production Rust. No bridge, source activation, diff,
gate or benchmark is claimed at this checkpoint.

## Approval gate

Approve this concrete unit and its first implementation scope before bridge
generation. If approved, the next checkpoint will report the bridge, recorded
case count, diff, benchmark, gate output and any behavior risks before asking
to proceed to the following unit.
