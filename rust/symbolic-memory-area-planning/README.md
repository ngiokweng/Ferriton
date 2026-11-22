# Native memory-area checkpoint

ADR-046 characterizes the remaining callback-free SymbolicEngine memory-area
overloads for ARM32 and AArch64, plus the explicit array-store concretization
flag. This is a planning checkpoint; the Rust implementation is pending
approval of the [single proposed unit](../symbolic-memory-area-plan.md).

The 250 scenarios each run ten times identically, producing 1,210 observation
rows and 11,810 independent assertions per corpus pass. The five mode settings
cover bitvector, aligned, array, array+aligned and optimized arrays. Lengths
include 0, 3, 5, 17, 65 and 129 bytes, with both 32-bit and 64-bit address
boundaries. Another 22 invalid requests have a stable adapter rejection.
All 25 retained adapters freshly replay 31,541/31,541 cases against native
code and 31,541/31,541 against Rust. All 1,590 frozen preexisting artifacts
and 39 source-lock entries are preserved.

- [Inputs](inputs.jsonl) and [exact native observations](observations.jsonl)
  are ready for recording after implementation approval.
- [Validation](validation.json), [analysis](analysis.json),
  [source inventory](source-inventory.json) and [retained map](port-map.json)
  identify the pinned source, binary and current Rust evidence.
- [Observer](native/observe.cpp), [adapter](adapter/symbolic_memory_area.py)
  and [corpus](corpus.py) reproduce the new native behavior.
- [Baseline](baseline.json) freezes the current uncommitted workspace as
  well as committed files. The four allowed documentation updates have
  exact before-images in `before/rust`.

Rebuild and verify from the Ferriton repository root:

```powershell
$taskCmake = 'C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
& $taskCmake -S rust/symbolic-memory-area-planning/native -B rust/symbolic-memory-area-planning/native-build
& $taskCmake --build rust/symbolic-memory-area-planning/native-build --config Release --parallel
python rust/symbolic-memory-area-planning/verify.py
```

The verifier independently checks IDs, owners, variable widths/origins,
queries, concrete/symbolic values, lazy roots and retained reads. It freezes
new evidence on the first run and rejects changes on later runs, while
replaying every retained native and Rust corpus. It adds no Rust production
code, changes no old recording, and claims no new gate or benchmark result.

The native overloads have no direct Python tests: the public Python binding
exposes only the scalar symbolization/read and byte/access query APIs.
These C++ fixtures directly call the selected overloads rather than replacing
them with Python loops. Array histories and byte maps intentionally have
different ownership/query behavior, documented in the plan.
