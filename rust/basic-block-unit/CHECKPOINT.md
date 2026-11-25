# Standalone BasicBlock checkpoint

ADR-103 completes the user-approved ADR-102 value-container unit
(2026-11-24), claim `codex-basic-block-2026-11-24` (done).
[Validation](../basic-block-integration/validation.json) |
[Preservation](../basic-block-integration/AUDIT.md) |
[Measured map](../basic-block-integration/PORT_MAP.md) |
[Native contracts](../research/basic-block-contracts.md).

## Production behavior

`ferriton_ast_foundation_core::BasicBlock` is a shared, binding-free type
beside Instruction. It copies supplied instruction values and retains shared
AST/expression handles. Vector construction preserves supplied addresses;
`add` rebases only a new non-first instruction to the previous next address.
Sizes count instructions, including zero-sized metadata. Full-u32 size
metadata remains accepted without slicing or decoding. Next addresses wrap
modulo 2^64, including ARM32 addresses above 2^32.

`remove` returns false without mutation for invalid positions and never
rebases surviving addresses. It assigns each successor into its destination
slot before popping the tail, preserving initialized destination Thumb.
Assignment and clone_from similarly preserve overlap slots and clone any new
suffix. Both empty endpoint diagnostics match the native messages exactly.
Display joins Instruction text with LF and no trailing LF.

The type uses std and existing verified Instruction only. No production
dependency, unsafe code, execution engine or original-runtime call is added.
Root Cargo adds only the new verification package and workspace membership;
the normal production dependency tree contains no Python/PyO3/observer.

## Approved boundaries

Native Instruction copy construction leaves Thumb uninitialized. The native
observer never reads that field; it does not query then normalize a value.
New Rust copies follow ADR-029 false. Rust Vec growth retains initialized
existing values, where reallocated native copies have no defined Thumb
parity. Initialized native assignment/erase slots are queried separately,
after explicit initialization and without subsequent copy construction of
the queried slots. Direct Rust tests establish the safe rules independently.

The live `instructions_mut` accessor exposes Rust Vec move/allocation
semantics. Arbitrary external Vec operations do not promise C++ vector
Thumb/capacity behavior; BasicBlock's own methods preserve the characterized
slot rules. Native member-alias add is represented by copying to a local
before mutable Rust entry. Native self-assignment is a no-op; the bridge
does not construct simultaneous safe-Rust aliases to imitate its syntax.

No arbitrary graph/destructor lifetime, allocator-exhaustion/message,
stream-manipulator/flush or null-pointer stream parity is claimed. Context
block/filter/control-flow-stop decoding, ARM execution/IR, active lifecycle/
donor routing, custom callback LEA/size edits, solver and LLVM remain later
units. Existing Capstone remains partial (Rust 5.0.6 versus native 5.0.7);
BasicBlock does not decode through either version.

## Evidence

All 1,431 native cases were recorded before shared production edits,
including all 1,220 frozen planning inputs. Exact diff passes 1,431/1,431;
gate passes 12/12. Four shadow modes have zero mismatches, and 24 additional
transport traps match. No recording, tolerance, waiver or generated binding
was changed. The gate scans the adapter, which catches native endpoint
exceptions; direct tests and frozen cases independently reach both exact
endpoint error messages. Locked offline workspace checks cover the root
lockfile despite the gate's unit-local lockfile warning.

The unchanged native planning matrix repeats 1,146 scenarios ten times:
11,460 exact comparisons, 17,766 complete defined rows and 59,022 explicit
source-derived checks/pass. The independent model derives container
transitions, address arithmetic, endpoint errors, printing, value isolation,
shared anchored identities and initialized Thumb rules. Complete seed
operand/effect payloads remain native regression inputs rather than an
independent graph implementation. Every final defined row remains in exact
native/Rust comparisons without projection.

Twelve binding-free tests cover the actual public API, copied-false policy,
assignment/erase slot Thumb, raw Vec moves, growth retention, full-u32 sizes,
wrapping addresses, exact errors, value-isolated immediate edits, shared
graph handles and Unicode printing. Two bridge tests cover strict typing
and full-width fixture behavior. Workspace fmt, locked offline all-target
check, warnings-denied Clippy, 876 tests and debug/release builds pass.

All 53 retained adapters freshly match 98,381 native/Rust cases. The measured
map contains 54 adapters/99,812 cases and retains original recording pins.
These are verification seams, not a whole-library completion metric.

Final isolated scenario timing is 848.112 us native versus 724.562 us Rust
(1.17x), with a ship verdict. This includes fixture setup, JSON, full
observations and bridge costs; it is not direct API or application speed.
An earlier concurrent measurement is archived separately and is not used as
the checkpoint timing. [Benchmark](../basic-block-integration/bench.json).

## Preservation and reproduction

The initial dirty boundary of 6,785 files is preserved through 6,778 unchanged
files and seven exact before-images. The initial six-file implementation
allowlist remains unchanged; a separate documented extension preserves the
skill-required BasicBlock glossary mapping. Frozen planning, prior native
artifacts, recordings/generated bindings, source/dependency pins and
historical verifier boundaries retain bytes. No original-source activation
or next-unit work occurs.

```powershell
$blockPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$blockPythonRoot;$env:PATH"
python rust/basic-block-unit/verify.py
```

Use isolated Python 3.14.6. Phases are workspace, retained, unit, bench and
report. Keep compilation separate from DLL-loaded verification. The initial
unit run reuses already observed passing tool output only with exact source
fingerprints; ordinary reproduction runs fresh build/diff/gate. Historical
replay mechanics are rebound in memory under this checkpoint only; prior
verifiers are not resealed. The frozen native observer must retain its pin;
a toolchain rebuild requires separately audited evidence.

Stop at this completed unit. Load rust-anything on continuation; the next
proposed unit is separately planned Context in-place BasicBlock disassembly.
The whole ARM32/AArch64 library migration remains incomplete.
