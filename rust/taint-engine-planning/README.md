# ARM TaintEngine native planning checkpoint

ADR-048 records 442 native scenarios and 21 malformed requests for the
proposed ARM32/AArch64 TaintEngine unit. Each scenario produces identical
output across ten runs. The verifier checks 5,822 assertions per pass and
replays all 32,034 cases from 26 existing adapters against both native and
Rust implementations. [Implementation plan](../taint-engine-plan.md) ·
[Validation](validation.json)

The C++ observer calls the pinned Triton DLL. It records register and byte
sets, operation return values, current and retained expression flags,
aligned owners, array roots, allocator counters and errors. Both typed and
OperandWrapper overloads are exercised. The corpus covers pointer modes,
overlapping ranges, mismatched widths, zero-byte accesses and wrapping
addresses. [Observer](native/observe.cpp) · [Corpus](corpus.py) ·
[Inputs](inputs.jsonl) · [Observations](observations.jsonl)

Rebuild and verify from the Ferriton root:

```powershell
$taskCmake = 'C:/Program Files (x86)/Microsoft Visual Studio/18/BuildTools/Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin/cmake.exe'
& $taskCmake -S rust/taint-engine-planning/native -B rust/taint-engine-planning/native-build
& $taskCmake --build rust/taint-engine-planning/native-build --config Release --parallel
python rust/taint-engine-planning/verify.py
```

The verifier checks the DLL and source hashes, the pinned checkout and 1,694
preexisting files. Use it against the planning snapshot. Once implementation
changes the workspace baseline, its own verification will serve as the
current checkpoint. [Baseline](baseline.json) · [Verifier](verify.py)
