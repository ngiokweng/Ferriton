# ARM Context concrete callback native checkpoint

The observer links the pinned Triton DLL and calls the C++ Context API directly.
On both ARM32 and AArch64, 210 scenarios and 32 malformed requests repeat
identically across ten runs. The verifier compares 2,082 ordered observation
rows per pass with expectations specified separately in Python. The 28
existing adapters match all 33,124 cases in each of the native and Rust replays.
[Validation](validation.json)

The coverage spans callback order and identity, all pairs of concrete callback
kinds, first-error and suppression behavior, scalar and area access, width
validation, Context lifecycle, and symbolic sync after successful or partial
physical writes. Both native area setter overloads are exercised. The
independent checks assert ordered events and state before and after dispatch,
including full 512-bit write values and wrapped addresses.
[Observer](native/observe.cpp) | [Expectations](corpus.py) |
[Frozen observations](observations.jsonl)

From the Ferriton root, build the observer and run the verifier using VS
Build Tools and the existing pinned Triton build.

```powershell
$taskCmake = 'C:/Program Files (x86)/Microsoft Visual Studio/18/BuildTools/Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin/cmake.exe'
& $taskCmake -S rust/context-callback-planning/native -B rust/context-callback-planning/native-build
& $taskCmake --build rust/context-callback-planning/native-build --config Release --parallel
python rust/context-callback-planning/verify.py
```

This checkpoint is ready for review and approval of its single Rust unit.
The verifier checks the current workspace against the planning baseline.
Preserved source and artifact hashes are part of the verification.
[Implementation plan](../context-callback-plan.md) |
[Verifier](verify.py) | [Source inventory](source-inventory.json)
