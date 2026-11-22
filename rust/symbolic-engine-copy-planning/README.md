# Native SymbolicEngine copy/assignment checkpoint

ADR-044 records the callback-free copy construction and assignment contract
of Triton's ARM32/AArch64 symbolic engine. It is a native planning checkpoint;
the Rust implementation has not started.

The 31 native fixtures run ten times each with identical output. One corpus
pass contains 251 observation rows and 973 independent contract assertions.
Twelve invalid requests return the stable adapter rejection. The three exact
native lookup errors cover expired expressions, missing expressions and dead
variables after copying. The verifier also replays all 24 existing adapters
against both native code and their built Rust modules, with 31,287/31,287
matching cases on each side. All 1,556 preexisting baseline files and 39
source-lock entries are preserved.

The significant new boundary is array assignment: the native copy constructor
copies `memoryArray`, but `operator=` leaves the destination root unchanged.
The fixtures verify empty/populated roots, separate contexts, ID collisions,
later variable updates and writes. The [proposal](../symbolic-engine-copy-plan.md)
preserves this behavior and specifies one Rust implementation unit.

- [Inputs](inputs.jsonl): 31 native fixtures plus 12 invalid requests, ready
  for `rust-anything record --inputs` after implementation approval.
- [Observations](observations.jsonl): exact return strings for those inputs.
- [Analysis](analysis.json): one ready PyO3 unit, wave 0, no blocked/keep units.
- [Validation](validation.json), [source inventory](source-inventory.json),
  [prior artifact baseline](baseline.json) and [retained map](port-map.json).
- [Native fixture observer](native/observe.cpp) and
  [Python adapter](adapter/symbolic_engine_copy.py).

Rebuild and verify from the Ferriton repository root:

```powershell
$taskCmake = 'C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
& $taskCmake -S rust/symbolic-engine-copy-planning/native -B rust/symbolic-engine-copy-planning/native-build
& $taskCmake --build rust/symbolic-engine-copy-planning/native-build --config Release --parallel
python rust/symbolic-engine-copy-planning/verify.py
```

The verifier checks the original pin and worktree, linked Triton binary,
source hashes, repeated native results, independent contract assertions and
every retained native/Rust case. It freezes new evidence on the first run and
rejects a changed result on later runs. Replays only update ignored tool
metadata. It does not regenerate old recordings, waive a gate, build a new
Rust unit or claim whole-library equivalence.
