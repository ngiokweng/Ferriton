# Native register expression removal checkpoint

ADR-042 freezes the native register-removal behavior of Triton's ARM32 and
AArch64 `SymbolicEngine`. The observer records 13 cases, ten identical runs
per case and 36 observation rows per pass, including same-ID handles from a
second engine. The adapter rejects eight malformed requests and preserves the
exact registry lookup failure after removal. The 23 already-portable adapters
still match all 31,063 recorded cases.

- [Inputs](inputs.jsonl) and [native observations](observations.jsonl)
- [Validation and source fingerprints](validation.json)
- [Implementation proposal](../symbolic-register-removal-plan.md)

Rebuild and verify from the Ferriton root with Visual Studio CMake:

```powershell
$cmake = 'C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
& $cmake -S rust/symbolic-register-removal-planning/native -B rust/symbolic-register-removal-planning/native-build `
  "-DTRITON_SOURCE=$((Resolve-Path ../Triton).Path)" `
  "-DTRITON_BUILD=$((Resolve-Path rust/oracle-native/triton-507-build).Path)" `
  "-DTRITON_CAPSTONE_INCLUDE=$((Resolve-Path rust/oracle-native/capstone-507-prefix/include).Path)"
& $cmake --build rust/symbolic-register-removal-planning/native-build --config Release --parallel
python rust/symbolic-register-removal-planning/verify.py
```

The Python adapter and C++ observer are planning evidence only. No production
Rust implementation was started in this checkpoint.
