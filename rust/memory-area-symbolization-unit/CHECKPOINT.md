# Callback-aware memory-area symbolization implementation

ADR-075 implements the user-approved [ADR-074 plan](../memory-area-symbolization-plan.md),
claim `codex-memory-area-symbolization-2026-11-24`.
[Validation](../memory-area-symbolization-integration/validation.json) |
[Preservation audit](../memory-area-symbolization-integration/AUDIT.md) |
[Measured map](../memory-area-symbolization-integration/PORT_MAP.md).

## Production change

`ArmContext::symbolize_memory_area(address: u64, size: usize)` and its scoped
`CallbackContext` counterpart now return `Result<(), String>`. The owning
method checks symbolic-engine availability before the empty-range no-op,
then calls the existing callback-aware direct operation for each ascending
fresh one-byte operand with an empty alias. Every returned variable is
released before the next iteration. Both guest architectures use u64 wrapping
addresses; a range can exceed the direct operand's 64-byte width limit.

The wrapper preserves callback order and suppression, mutable operands,
captured raw writes, independently consumed IDs, nested range calls, weak
lifetimes and first-error prefix effects. A scalar array replacement can
fail at the next byte without rolling back the preceding owner. The existing
callback-free registry and seeding APIs remain separate. There is no new
production dependency, instruction effect or attachment sweep.

## Verification

The new verification adapter matches 2,940/2,940 recorded cases, including
all 2,729 immutable planning inputs. Its source-aware gate passes 12/12.
Four generated shadow modes each replay every case with zero mismatches;
the per-unit original override is checked against the generated mode selector.

Seven binding-free integration tests exercise engine-check precedence,
empty ranges, missing concrete bytes, 65-byte and wrapping ranges across
four storage modes, fresh operands, earlier callback writes observed by
later bytes, first/middle/last failures, consumed IDs, concrete retry
suppression, immediate weak expiry, nested scoped calls and delayed
array-sort failure. Two verification-crate tests cover transport tokens,
duplicate decoded keys and the unconfigured empty-range error.

The unchanged native observer repeats all 2,626 planning scenarios ten
times, checking 323,682 independent assertions over 392,802 rows per pass.
All 2,940 original cases freshly match. The unchanged supplemental validator
checks 640 lifetime assertions in 192 frozen scenarios. Exact Rust diff
reproduces those complete rows. Only explicit assertions are independently
derived; unchecked fields remain native regression evidence. The later-byte
mutation test is a binding-free Rust witness, not an added native scenario.

All 39 retained adapters freshly match 51,270 native/Rust cases after rebuild.
The measured map contains 40 adapters and 54,210 cases with unchanged
recording source pins. Workspace fmt, locked offline all-target check,
warnings-denied Clippy, 712 tests, debug and release builds pass.

The bridge-inclusive fixture benchmark measures 668.48 us native versus
464.89 us Rust per call, 1.44x. Tool verdict: "Ship it: every function is
faster in Rust, call included." This measures fixture setup, callback
observations, serialized transport and printing, not ARM execution or
whole-application speed.

## Preservation and reproduction

The initial 4,224-file dirty boundary is preserved through 4,217 unchanged
artifacts and seven exact approved before-images. Production changes are
the two methods in arm-context-core; the Cargo delta adds only this
verification package. All prior plans, recordings, generated bindings,
source locks, historical verifiers and existing dirty work remain preserved.
All 39 source-lock entries, 51 researched source fingerprints and native
binary identities are checked. No known difference or float tolerance is
introduced. Historical validation reports retain their original hashes.

From the repository root, use the retained isolated runtime:

```powershell
$areaPythonRoot = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none"
$env:PATH = "$PWD/rust/context-lea-planning/native-build/venv/Scripts;$areaPythonRoot;$env:PATH"
python rust/memory-area-symbolization-unit/verify.py
```

Phases are `workspace`, `retained`, `unit`, `bench` and `report`. Keep builds
and DLL-loaded phases in separate processes. The source-built gate tool
fingerprint remains the one in context-lea-integration/tool-build.json;
facade and unchanged C++ observer both contribute to source-size accounting.
No generated wrapper or frozen recording is edited.

Stop after this implementation checkpoint. No original source binding is
activated. Other instruction/concretization allocation hooks, callback-list/
mode/Context lifecycle mutation, BasicBlock simplification, segment arithmetic,
ARM execution/IR, solver and LLVM remain separate. Existing Rust borrow
conflicts remain explicit errors. Native allocation failure, ID wraparound,
unsupported forged metadata, inconsistent private state, invalidated raw
references, cyclic graphs and unbounded recursion retain earlier exclusions.
Finite witnesses do not establish complete public API or application equivalence.
