# Instruction / OperandWrapper native planning checkpoint

See [the single implementation proposal](../instruction-plan.md) and
[primary-source research](../research/instruction-contracts.md). This directory
contains native characterization; no Rust implementation, bridge or fresh Rust
gate/benchmark is claimed.

The generated extension reuses the frozen AST/path seam, linking the pinned
Triton DLL. New operations call actual native constructors, getters, setters,
copy/assignment, effect sets and queries. It implements no execution engine.

| Evidence | Result |
| --- | ---: |
| Native scenarios, each repeated ten times | 1,003 |
| Operations per run | 22,568 |
| Held AST kinds, each in all three representations | 55 |
| Held bit widths | All 512 |
| Reachable native Instruction errors | 2 |
| Original method bodies, each run twice | 9 |
| Retained AST/path cases, exact native replay | 9,792/9,792 |
| Prior artifact baseline | 894 |

The native set observation retains first-key ordering; tied-key rows are a
labelled membership projection, explicitly excluding pointer-dependent tie
iteration. Real hash collisions and first-inserted metadata are tested.
Native copied Thumb is explicitly set before any read. The implementation
proposal requests approval of these defined scope boundaries.

Reproduce from the Ferriton root:

```powershell
$cmake = 'C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
& $cmake -S rust/instruction-planning/native -B rust/instruction-planning/native-build `
  "-DTRITON_SOURCE=$((Resolve-Path ../Triton).Path)" `
  "-DTRITON_BUILD=$((Resolve-Path rust/oracle-native/triton-507-build).Path)" `
  "-DTRITON_CAPSTONE_INCLUDE=$((Resolve-Path rust/oracle-native/capstone-507-prefix/include).Path)"
& $cmake --build rust/instruction-planning/native-build --config Release --parallel
python rust/instruction-planning/verify.py
```

`verify.py` independently asserts the contract, checks repeated native results,
original-source/DLL/seam fingerprints, nine selected unchanged original methods,
malformed transport, all old AST/path corpora, the measured adapter map and the
preservation baseline. `inputs.jsonl` and `observations.jsonl` are native
planning evidence, not a Rust port's cases or a passing Rust gate. Prior numeric
and gate reports remain unchanged historical evidence.
