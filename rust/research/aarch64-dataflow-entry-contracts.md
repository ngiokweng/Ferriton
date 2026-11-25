# AArch64 data-flow execution entry contracts

Source research for F1, 2026-11-25. Native paths below are relative to
`rust/oracle-native/triton-pinned/`, commit
`0ff0315021c416995e169334b25eb84f818caaeb`. Rust paths are relative to the
repository root. This is source analysis, not new gate or replay evidence.

## Entry points and block ordering

- `Context::processing(Instruction&)` checks the architecture, disassembles
  the actual instruction, then calls the IR builder
  (`src/libtriton/context/context.cpp:602-605`). Decode writes survive an
  eventual execution failure.
- `Context::processing(BasicBlock&, addr)` checks architecture, disassembles
  the **entire live block first**, then builds semantics for the block
  (`context.cpp:609-612`). A late decode failure therefore leaves earlier
  decoded instructions changed but executes no instruction from that call.
  A later execution failure retains the already-decoded later instructions.
- `buildSemantics(Instruction&)` and `buildSemantics(BasicBlock&)` check the
  IR builder and execute prepared metadata without decoding or rebasing
  (`context.cpp:619-627`). Architecture guard text is
  `Context::checkArchitecture(): You must define an architecture.`;
  IR guard text is `Context::checkIrBuilder(): IR builder is undefined, you
  should define an architecture first.` (`context.cpp:192-200`). These guards
  run even for an empty block.
- Architecture block decode iterates stored instructions in place, assigns
  the current local address, decodes, then adds the decoded size to its
  local wrapping `uint64` cursor (`src/libtriton/arch/architecture.cpp:243-252`).
  It neither copies the block nor follows a branch/physical PC to select
  another stored instruction. Zero-label PC fallback does not replace that
  local cursor; reuse the already verified Rust `disassemble_block`.

`src/libtriton/arch/irBuilder.cpp:113-130` defines block execution:

1. Snapshot the initial number of stored instructions and iterate live
   instructions in vector order.
2. Build that instruction's semantics, including normal post-IR processing.
3. If its fault is nonzero, return that fault immediately. Do not perform
   the branch-after-instruction check or execute a later instruction.
4. Otherwise decrement remaining count. If this instruction is control flow
   and more instructions remain, throw
   `IrBuilder::buildSemantics(): Do not add instructions in a block after a branch instruction.`
   The current instruction's effects have already completed; later
   instructions have not executed. This test uses `isControlFlow()`, not
   only `isBranch()`, and depends on current prepared/decoded metadata.
5. Empty and successful blocks return `NO_FAULT`. A final control-flow
   instruction is permitted. No automatic rollback, PC-driven reordering,
   or per-instruction disassembly belongs in prepared block execution.

Single-instruction common IR initializes each memory operand's LEA before
pre-IR clears old expressions/effects; it then dispatches by the active
Context architecture and finally postprocesses even a returned fault
(`irBuilder.cpp:64-110`). Exceptions bypass the later stages while retaining
completed effects. Reuse ADR-111's verified ordering, not a second IR engine.

## Live Rust storage and scoped execution

`rust/arm-context-core/src/lib.rs:42-61` already has a `LiveInstruction`
abstraction for exclusive `&mut Instruction` and shared `InstructionHandle`
storage. The existing decoder releases each short `edit` borrow before
callbacks (`:466-502`). `BasicBlock` stores `Vec<Instruction>` and exposes
live mutable storage (`rust/ast-foundation-unit/src/port.rs:3904-3980`).
Its clone/from-instructions/add paths copy values with ADR-029's false-Thumb
policy, so cloning a complete instruction to execute a block can change
observable metadata. Iterate the original values instead.

Existing instruction-aware AST and expression factories currently accept
`&InstructionHandle` (`rust/arm-context-core/src/lib.rs:956-1233`). A shared
internal live-storage helper can support both storage forms while retaining
the public handle API. Use short effect-publication edits; no instruction,
CPU, registry or AST RefCell guard may span callback dispatch. Do not move
state into a second Context or silently clone Instructions to escape a
borrow. Factories intentionally return the actual final attached expression
after nested callback allocations; retain that tail behavior.

`CallbackContext` owns `&mut ArmContext` (`lib.rs:1720-1722`) and existing
scoped methods delegate directly to `self.owner`. New processing/prepared-
semantics/block methods should use the same owner and common implementation,
including nested calls on distinct instruction values. Concrete callbacks
already suppress only their active kind; an escaping callback error leaves
that kind sticky (`lib.rs:790-823,892-916`). Symbolic simplification callbacks
do not use this suppression (`:741-760`). Do not add unconditional cleanup
around execution or duplicate suppression state. Caller-held/suspended
aliases still need explicit safe Rust handling rather than unsafe access.

## Reusable local tools

The isolated runtime used by the existing oracle and PyO3 bridges is:

```powershell
$f1PythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$f1PythonRoot;$env:PATH"
$env:PYO3_PYTHON = "$f1PythonRoot/python.exe"
& "$f1PythonRoot/python.exe" --version
```

This is Python 3.14.6, with pinned Capstone 5.0.7 available in the adjacent
venv. Its location and environment are established by
`rust/ir-nop-unit/CHECKPOINT.md` and `rust/context-lea-plan.md:91-100`.

- Native library/import library: `rust/oracle-native/triton-507-build/src/libtriton/Release/{triton.dll,triton.lib,capstone.dll}`.
- Native includes: pinned `src/libtriton/includes`, generated
  `rust/oracle-native/triton-507-build/src/libtriton/includes`, and
  `rust/oracle-native/capstone-507-prefix/include`.
- Observer CMake template: `rust/ir-nop-planning/native/CMakeLists.txt`.
  Build only the new observer against those retained artifacts with C++17
  and `/utf-8`; copy the retained triton/capstone DLLs beside its DLL.
- Build-script pattern: `rust/ir-nop-planning/build.py` loads
  `rust/context-lea-planning/rebuild.py::cmake()` to locate Visual Studio's
  CMake, then configures `-G "Visual Studio 18 2026"` and builds
  `--config Release --parallel 4`. Build and DLL-loaded verification must
  run in separate processes so Windows does not lock the library to rebuild.
- Reusable native serialization: `rust/context-disassembly-planning/native/observe.cpp`
  defines full initialized Instruction/operand/effect/graph observations;
  `rust/ir-nop-planning/native/observe.cpp` includes it and extends the
  fixture. Review the serializer domain before reuse; these files are
  frozen historical artifacts, not places to edit F1's behavior.
- Audited rust-anything CLI:
  `rust/context-lea-integration/tool-target/debug/rust-anything.exe`.
  `tool-build.json` records executable SHA-256
  `42ff3cdc69f18f2b5f03776dd089681d229a5d7ed7a0e009742c8f36de576d8e`.
  Use it directly for analyze/bridge/record/build/diff/bench/shadow/gate/map.

## Retained regression and map reuse

`rust/ir-nop-unit/verify.py::legacy()` (`:117-137`) is the latest complete
native replay composition: it loads
`rust/context-lea-planning/verify.py::native_replay` and uses the multi-export
Rust replay from `rust/callback-removal-planning/verify.py::rust_replay`.
Registration/removal native adapters need its explicit multi-export branch.
Other adapters are loaded from `rust/reference/<name>.py`; old binary pins
are rebound only in memory to the verified rebuilt library, retaining
source fingerprints and frozen expected results. JSONL must split only on
LF, because recorded strings contain literal Unicode line separators.

The Rust replay (`callback-removal-planning/verify.py:102-114`) loads each
Cargo-built extension directly from `target/debug/<package_name>.dll` and
dispatches the recorded export name. It does not require rewriting cases
or generated bindings. New milestone orchestration can reuse these helper
functions in memory with its own preservation boundary; calling the old
top-level `main` executes historical file/count assertions and is not a
current validation receipt.

For the full map, reuse
`rust/memory-concretization-planning/verify.py::measured_map` (`:202-242`),
as `rust/callback-clear-unit/verify.py::measured_map` already does (`:286-295`).
Supply current `HERE/ROOT`, unit list, adapter/case counts, checked command
runner and evidence writer. It stages copied manifests/references, preserves
recording source pins (including historical CRLF/LF), runs `map --check`,
and writes the measured PORT_MAP. Do not refresh original recordings merely
to accommodate relocated paths or reseal earlier receipts.

Existing workspace-check command selection is in
`rust/callback-clear-unit/verify.py::workspace` (`:149-167`); copy or compose
its command definitions without its obsolete exact test-count assertion.
Run focused affected checks during F1 development and the full retained
corpora/workspace/map only at its integration milestone, per ADR-112.
