# Context single-instruction disassembly: proposed next Rust unit

ADR-098, claim `codex-context-disassembly-plan-2026-11-24`, prepares one
implementation unit after completed ADR-097. The user's continuation starts
this planning checkpoint. Approval of the concrete unit below is required
before bridge generation, recording or production edits.

[Primary-source contracts](research/context-disassembly-contracts.md) |
[Complete native observations](context-disassembly-planning/observations.jsonl) |
[Validation](context-disassembly-planning/validation.json) |
[Measured retained map](context-disassembly-planning/PORT_MAP.md).

## Proposed API and behavior

Add documented `ArmContext::disassemble(&mut self, instruction: &mut Instruction)
-> Result<(), String>` and the matching `CallbackContext` delegate. Decode
one existing shared instruction in place using the actual current CPU and
its existing Capstone/IT state. This connects already ported CPU conversion
and instruction data contracts; it introduces no execution/IR behavior.

Preserve native mutation order and errors:

- Check configured architecture first. Size zero then fails before operand
  clearing, callback dispatch or metadata changes. Nonempty input clears
  only operands before PC fallback; it never calls `Instruction::clear`.
- Address zero reads the current PC through owning callbacks once. Explicit
  nonzero addresses skip the read. The callback can change PC/Thumb, and a
  failure retains committed mutations and sticky register suppression.
- Capture ARM32's decoder mode before the PC callback. Use that selected
  handle while retaining the live Thumb flag for instruction metadata and
  native postprocessing. An effective PC of zero is a final address, not a
  request to perform another fallback read.
- Apply header and operand writes as they occur. Preserve partial instruction
  updates on nested IT and operand-conversion errors, along with decoder IT
  progression. Do not turn the operation into an atomic final-snapshot copy.
- Preserve AArch64's stored instruction Thumb, ARM32's refined opcode prefix,
  the physical opcode tail, sticky branch/control-flow flags and every
  untouched effect/undefined/expression object and AST root.

The safe API must guard size greater than the 16-byte allocated buffer before
forming a slice, returning a documented Rust boundary error (proposed text:
`Instruction::disassemble(): Opcode size exceeds the 16-byte buffer.`).
Native reads in that domain are outside the characterized safe contract;
this is not a known-difference waiver for any recorded case.

## Integration design and dependencies

Refactor the existing CPU conversion loops to expose a typed stream of
instruction updates. Add small std-only event/operand values alongside the
existing shared architecture values, with plain Register/Immediate payloads
and a memory payload containing ranges, base/index/segment, displacement,
scale and PC-relative metadata. These values must not reference AST/Context
or depend back on either CPU. The owning Context lowers them to the existing
Instruction/OperandWrapper/MemoryAccess types.

Use one conversion algorithm per CPU. Existing JSON/snapshot entry points
consume the same conversion path and preserve their public results and error
prefixes. The new internal CPU path accepts an already resolved address and
an explicit saved ARM32 decoder selection. It emits writes before fallible
later stages. Keep actual live Thumb and IT state on the owning CPU; do not
construct a second ConcreteCpu or swap its state temporarily. The existing
`concrete-cpu-core` snapshot types remain compatible; their forced fresh
AArch64 Thumb value must not leak into the in-place operation.

Production changes are confined to the two CPU implementation files, shared
architecture-value source, Context's CPU adapter/owner/scoped methods and
focused direct tests. Existing generated bindings remain tool-owned. No
new external production crate, unsafe code, graph ownership policy, solver,
activation or decoder-version upgrade is proposed. New verification-only
PyO3 transport uses the established pattern and stays outside production.

Dependency fits: std shared values are sufficient; the existing Capstone
binding is a **partial** fit because Rust uses 5.0.6 and the oracle 5.0.7.
The retained finite decoder corpus and new complete observations establish
only their measured domains. There is no verified drop-in crate for Triton's
in-place mutation semantics; those are application code being ported.
No new dependency with none/unknown fit is silently replaced.

## Characterization and port order

The unchanged pinned native build observes 2,500 scenarios: 800 ARM, 800
Thumb, 800 AArch64 and 100 unconfigured. Ten repeat comparisons per scenario
give 25,000 exact deterministic comparisons. Each pass retains 27,426 complete
ordered rows and performs 306,134 counted source-derived checks. The matrix
includes fresh/seeded/reused instructions, zero/explicit/max addresses and
physical PCs, one/multiple opcode buffers, NOP/branch/return/load/indexed/
shifted/extended/system/vector controls, empty/invalid/unsupported operands,
Thumb IT progression/nesting, logging/mutating/failing PC callbacks, sticky
retry and disassembly inside a native memory-read callback.

All snapshots query actual instruction/CPU state. Seeded effects and shared
expressions retain anchored identities. This finite fixture does not prove
unanchored graph/destructor lifetimes. Complete IDs/text/operand payloads,
late-error partial metadata and hidden IT progression are unprojected native
regression evidence outside the independent invariant model. They still must
match in the eventual Rust diff. No normalization, float tolerance or
known-difference exception is proposed.

Six valid JSON variants and 88 invalid transport requests freeze 2,594
future bridge inputs. Exact-int validation rejects bool/float values;
duplicate/escaped keys and overwritten nonfinite values retain Python JSON
behavior. `rust-anything analyze` selects `context_disassembly.py` as the
only `start_here` unit: one package, wave 0, readiness 87, PyO3; no keep,
blocked or external-dependency entries. This is analysis of the verification
seam, not a claim that the entire C++ library is ported.

Analyzer risks were inspected at adapter lines 26, 29, 31 and 32: the set is
schema membership, `.index` selects a fixed architecture tuple, and strict
type checks precede unsigned native conversion. There is no source-language
string-offset or regex engine to port. The adapter currently has no tests;
its retained native corpus is characterization infrastructure.

After approval, execute this one unit:

1. Create the reference from the frozen adapter, changing only its DLL
   location. Analyze/bridge and record every frozen input plus generated
   edge cases **before** production edits. Check all original complete
   observations, not just modeled fields.
2. Add the typed update seam to the existing CPU conversion algorithms.
   Preserve all existing CPU/ConcreteCpu APIs, errors, decoder ownership and
   conversion rules. Add shared std-only data values without a Cargo cycle.
3. Implement owning/scoped in-place disassembly with early guards, selected
   decoder capture, callback-aware PC fallback and incremental application.
   Use current shared operands/factories, never JSON in the new Context API.
4. Implement only the generated unit's `src/port.rs` verification adapter;
   refresh generated signatures when needed. It must query actual Rust
   instruction fields, active/inactive operands, roots, effects and identity.
5. Add binding-free owner/scoped and CPU-stream tests for all failure stages,
   retained effects/roots, maximum wrapping addresses, PC-zero single read,
   selected/live Thumb split, ARM32 IT persistence, opcode tail, AArch64
   Thumb preservation and sticky flags. Verify the safe oversized-buffer
   guard separately without claiming a native out-of-bounds counterpart.
6. Build/diff all recorded cases, benchmark with scenario/bridge costs
   disclosed, run four shadow modes and pass the source-aware gate. Rebuild
   and replay all 51 retained adapters; run locked offline workspace checks,
   save a new measured map and preservation receipt, then stop at this unit.

Other Context APIs, decoding from memory/BasicBlock, complete instruction
families, active lifecycle/donor replacement, mutation of the same suspended
instruction through callback aliases, ARM execution/IR, solver and LLVM stay
separate. The whole-library migration remains incomplete.

## Preservation and reproduction

All 6,349 initial files retain their boundary: 6,346 remain in place and the
three updated tracking documents have exact before-images. Production Rust,
Cargo, existing recordings/generated files, source locks, native dependencies
and historical evidence retain their bytes. Historical verifiers retain
their own boundaries and are not resealed.

The checkpoint freshly verifies all 51 retained adapters against 91,803
native/Rust cases with unchanged recording source pins. Workspace fmt,
locked offline all-target check, warnings-denied Clippy, 827 tests and
debug/release builds pass. This is a native planning checkpoint, with no
new Rust bridge, diff, gate, benchmark, shadow or source activation claimed.

```powershell
$decodePythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$decodePythonRoot;$env:PATH"
python rust/context-disassembly-planning/build.py
python rust/context-disassembly-planning/verify.py
```

Phases: native, workspace, retained, map, report. Keep compilation separate
from DLL-loaded phases. Stop for approval of this concrete implementation
before bridge/recording/production changes; load rust-anything on continuation.
