# ARM Context and direct concrete callbacks

ADR-052 proposes one Rust unit for ARM32 and AArch64. A binding-free
`ArmContext` owns the active CPU, shared modes and AST context, symbolic
registry, taint engine and the four concrete callback lists. The unit
covers direct concrete register and memory access and the lifecycle that
controls callback and engine ownership. [Native evidence](context-callback-planning/README.md)

## Native contract

| Operation | Observed behavior |
| --- | --- |
| Register, remove, clear | Callbacks run in registration order. Duplicate identities run independently. Removal erases the first matching identity and reports `Unable to find callback for removal` if absent. |
| Reentry | A nested access of the active kind skips its callbacks, even for another register or address. The concrete operation proceeds. The other kinds can dispatch during that callback. |
| Callback error | The first error stops dispatch and leaves its kind suppressed on later operations. Removing the callback, clearing the lists, resetting Context and selecting an architecture all retain that suppression state. |
| Register and scalar memory access | Reads obtain the value after dispatch. Writes dispatch before committing and after checking the value width. A scalar `MemoryAccess` generates one event with the full operand and value. Register events preserve the original alias, such as AArch64 `w0`. |
| Area access | Dispatch once per byte in ascending offset order, including wrapped u64 addresses. Empty areas produce no events. A mid-write error leaves prior physical bytes committed and skips the symbolic sync pass for the entire area. |
| Synchronization | A successful register write concretizes the parent. A successful memory write concretizes bytes after the concrete write pass. With `MEMORY_ARRAY`, concretization still invokes the memory read callback, including when the store used `callbacks=false`. A sync read error leaves all physical writes and any earlier completed byte concretizations in place. |
| Lifecycle | An unconfigured Context accepts callback registration, rejects concrete reads and treats reset as a no-op. Clear keeps callbacks, modes, AST, symbolic and taint state while clearing CPU registers and memory. Reset retains the selected CPU, rebuilds AST and engines, clears physical state and empties callbacks and modes. Reselecting either architecture replaces the CPU and engines while preserving callback lists and modes. Rejected architecture selection preserves state. On ARM32, clear and reset preserve Thumb, while reselecting ARM32 initializes Thumb to false. A retained old AST node remains usable across transitions. |

Source references at the pinned Triton commit are `callbacks/callbacks.cpp:26`
for insertion, `:101` for first-match removal, and `:211` for concrete dispatch.
`context/context.cpp:251` defines architecture selection, `:366` defines direct
concrete access and write synchronization, and `:539` defines engine
lifecycle. `arch/arm/arm32/arm32Cpu.cpp:592` and
`arch/arm/aarch64/aarch64Cpu.cpp:603` define CPU dispatch granularity and
validation order. `engines/symbolic/symbolicEngine.cpp:138` defines the
callback-enabled read during array concretization. Paths start under
`src/libtriton/`. [Source fingerprints](context-callback-planning/source-inventory.json)

## Proposed Rust boundary

1. Add a plain `ferriton-arm-context-core` target over the existing ARM CPU
   cores, shared architecture types, modes and AST core. Use a private
   architecture enum for the CPU variants and reuse their concrete storage
   through `RegisterState` and `MemoryState`. The initialized state owns a
   `SymbolicRegistry` and a `TaintEngine`, with the same mode handle as the AST.
   Give Context explicit operations for architecture selection, clear and
   reset.
2. Represent the four callback kinds using typed Rust functions and stable
   caller-held identities. Keep insertion order and allow repeated
   registration of the same identity. Pass callbacks a scoped view of the
   owning Context with concrete access, symbolic state queries and the raw
   byte write used by the native CPU accessor. Clone a callable handle and
   end any borrow of the list before invoking it. Track suppression per kind
   and preserve it on `Err`. The callback view supports same-kind and
   cross-kind access with no duplicate state, raw pointers or `unsafe`.
3. Reuse the existing CPU width checks at the write boundary. Dispatch
   between validation and physical mutation. Split array synchronization
   at the concrete-byte read so callback reentry happens before borrowing
   the registry for the store and erasure. Share the actual array update and
   byte erasure with the callback-free registry path. Carry full-width
   values as `BigUint` and apply wrapping u64 byte offsets.
4. Use the existing PyO3/JSON bridge solely to replay the native observer.
   Keep the callback and Context code in a binding-free target with no new
   registry dependency. The current CPU targets retain their Capstone
   dependency and their existing verification paths.

The first unit supports callback registration changes between operations.
Later contracts cover callback table and lifecycle mutation during dispatch,
manual dispatch through C++ `processCallbacks`, binding-specific callable identity and lifetime,
LEA refresh after memory callbacks, callbacks during other symbolic
operations, symbolic simplification and ARM instruction integration.
Solver and LLVM services retain their separate capability decisions.

## Verification and order

`rust-anything analyze` ranks `context_callback.py` first in the portable
adapter package at wave 0 with PyO3 and one bridgeable export. It reports
no kept or blocked units and no external package dependencies. Its risks
are the fixture JSON shape and exact integer types, ASCII UTF-8 observer
transport, and stable registration and output order. The source-side
implementation follows the completed CPU, AST, symbolic and taint cores
in the project dependency plan.
[Analyzer output](context-callback-planning/analysis.json)

After approval, place the observer adapter under `rust/reference` and bridge
it. Record all 242 frozen inputs before editing Rust, then run build,
exact diff, bench, shadow and gate. Use the pinned source-built gate with
both the Python adapter and C++ observer in `size_sources`. Require exact
replay of the 28 retained adapters and all four shadow modes for the new unit.
Run locked workspace formatting, check, Clippy, tests and release build.
Add binding-free tests using both CPUs for the reentry matrix, asymmetric
failure order, alias ownership, wraparound and lifecycle transitions.
[Frozen inputs](context-callback-planning/inputs.jsonl)
