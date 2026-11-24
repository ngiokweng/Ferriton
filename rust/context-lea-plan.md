# Context LEA initialization and concrete read callback refresh

ADR-054 proposes one extension of the existing binding-free ARM Context and
symbolic registry. ARM32 and AArch64 share the implementation. The native
planning checkpoint covers direct, undecorated base/index/scale/displacement
addresses, PC-relative bases and subtracted indexes. It also covers the
memory-read callback dispatch that rebuilds an existing effective address.

## Native contract

| Boundary | Behavior to preserve |
| --- | --- |
| Context initialization | Both C++ declarations default `force=true`. Context accepts `force` but omits it when calling the engine. Context therefore replaces the concrete address for either supplied value. |
| Explicit engine initialization | Always rebuilds the LEA. `force=false` preserves a nonzero concrete address; zero addresses are initialized. `force=true` replaces the address on each call. |
| Address expression | The base is PC-relative when that field is nonzero, otherwise the active base register or zero. Add or subtract index times scale, then add displacement. Choose width from base, index, displacement, then CPU GPR width. |
| Register callbacks | Read the base and build its node before reading the index. A PC-relative base skips the base register read. A later index callback can change the physical base while the earlier constant or retained symbolic reference keeps its previous value. |
| Memory-read callback | After each successful callback, rebuild an already-present LEA and its concrete address with the engine's default true flag. The next callback sees that update. A missing LEA, absent hooks or `callbacks=false` causes no refresh. The actual physical read uses the final address. |
| Failure during dispatch | A memory hook error skips refresh. A register hook error during refresh leaves the old LEA and address in place. Memory-read suppression stays set in either case; register-read suppression also stays set when its own hook failed. Later reads preserve these states. |
| Retained nodes | Rebuilding replaces the memory operand's LEA handle. Old constant graphs keep their values. Variable updates propagate through retained symbolic references; concretizing the register removes the owner but preserves retained expression graphs. |
| Empty memory operand | A default operand with bit width below eight skips construction and retains an existing LEA sentinel. Unconfigured Context reports its symbolic-engine error before touching the operand. |

The pinned primary sources are `context/context.cpp:1057`,
`includes/triton/context.hpp:517`, `includes/triton/symbolicEngine.hpp:305`,
`engines/symbolic/symbolicEngine.cpp:928,1262` and
`callbacks/callbacks.cpp:211`, under `src/libtriton/`.
[Fingerprints](context-lea-planning/source-inventory.json) and
[semantic research](research/context-lea-contracts.md) tie these claims to
commit `0ff0315021c416995e169334b25eb84f818caaeb`.

## Proposed single Rust unit

1. Factor LEA construction in the existing `SymbolicRegistry`, preserving
   `init_lea_ast` as the true-force default. Add an explicit force variant,
   zero-width guard, PC-relative base and index subtraction. Share the existing
   AST factories and ownership model. Publish the new LEA and then its address
   only after every operand read and AST construction succeeds.
2. Factor register-AST construction so Context can provide the value from a
   callback-enabled concrete read. Construct each operand immediately after
   that read. Preserve the current symbolic owner, alias slice and retained
   graph behavior; do not pre-read both operands or create a second registry.
3. Add Context `init_lea_ast` with the observed ignored-force behavior and a
   mutable memory-read entry point `read_memory_with_lea(&mut MemoryAccess,
   callbacks)`. That entry point dispatches each existing memory hook, refreshes
   the operand while memory-read suppression remains active, then performs the
   final physical read. Keep the existing immutable direct-access API for its
   ADR-053 boundary; it can share this path using an operand clone. The new
   method explicitly exposes mutation of the caller's address and LEA.
4. Allow the scoped callback view to initialize and read a mutable operand
   through the same Context operations. Share the existing suppression flags.
   Add no raw pointers, `unsafe`, separate engine or production dependency.
5. After approval, copy the frozen adapter into `rust/reference/context_lea.py`,
   bridge `context_lea.py` as `context-lea-unit`, and record all 260 frozen
   inputs before production changes. Port only `src/port.rs` in the generated
   observer crate; keep the implementation in the existing binding-free cores.
   Run build, exact diff, bench, shadow and gate. Rebuild and replay all retained
   adapters, test both typed CPUs and run locked workspace checks.

This slice needs no additional Rust crate. The characterization bridge reuses
PyO3 and serde_json. The analyzer ranks `context_lea.py` first at wave zero:
one ready bridgeable export, no kept or blocked unit and no external dependency.
Its two reported high risks are tuple lookup and dictionary key-set validation;
the [research](research/context-lea-contracts.md) resolves both. Strict Python
JSON integer semantics, duplicate keys and ordered output remain part of the
adapter contract. [Analysis](context-lea-planning/analysis.json)

The next wave includes decoded shift/extend/vector/segment semantics, other
symbolic operations with callbacks, symbolic simplification and ARM instruction
execution. Callback-list or lifecycle mutation during dispatch, manual native
dispatch and binding-specific callable ownership retain their separate scope.

## Evidence and reproduction

The [verifier](context-lea-planning/verify.py) checks 216 native scenarios,
four valid transport variations and 40 invalid requests ten times each against
independent expectations. Its 260 inputs are frozen before a new Rust bridge.
It also replays the 29 retained native and Rust adapters against all 33,577
unchanged recordings. [Results](context-lea-planning/validation.json)

This checkout moved from the prior account and lacks the old DLL. The new
[rebuild script](context-lea-planning/rebuild.py) creates a detached pinned
source worktree, derives a Capstone import library from the version-checked
5.0.7 DLL, and builds 21 native verification projects with MSVC. Old fixture
generators run on isolated LF copies so their original source hash assertions
remain active. The replay harness checks the source pin, all 39 source-lock
entries and the newly recorded DLL fingerprint, then rebinds only obsolete
binary hash literals in process-local adapter copies. All native source
fingerprint assertions and recorded expectations still run. No historical
adapter, generator, manifest or recording is edited.

Python 3.14 is required: 3.12 emits different `bytes.fromhex()` error messages
for two retained invalid hex forms. The isolated runtime is Python 3.14.6,
matching the original minor version. Run from an x64 Visual Studio developer
PowerShell with Cargo, rust-anything and uv available:

```powershell
uv python install 3.14.6 --install-dir rust/context-lea-planning/native-build/python --no-bin --no-registry
uv venv --python rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe rust/context-lea-planning/native-build/venv
uv pip install --python rust/context-lea-planning/native-build/venv/Scripts/python.exe capstone==5.0.7
& rust/context-lea-planning/native-build/venv/Scripts/python.exe rust/context-lea-planning/rebuild.py --retained
& rust/context-lea-planning/native-build/venv/Scripts/python.exe rust/context-lea-planning/verify.py
```

`port-map.json` comes from rust-anything on isolated relocated manifest copies
and references with the line endings used by each original recording. The
stored root `rust/PORT_MAP.md` remains historical because its original absolute
paths refer to the prior account. [Relocations](context-lea-planning/manifest-relocations.json)

The planning baseline preserves 2,077 prior files and exact before-images of
the four documentation updates. Production Rust is unchanged. This checkpoint
does not claim a new port, gate result, benchmark or ARM execution support.
