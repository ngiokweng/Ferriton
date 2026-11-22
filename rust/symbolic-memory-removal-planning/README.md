# Native memory expression removal checkpoint

ADR-040 freezes 24 ARM32 and AArch64 scenarios with 80 observation rows per
pass. Each scenario produced identical native output in ten runs. The verifier
also checked eleven invalid adapter requests and replayed all 30,817 recorded
cases from the 22 existing adapters using their original implementations.

The native observer calls the C++ API directly because the Python binding
does not expose `removeSymbolicExpression`. The corpus uses only defined
two-byte accesses and keeps the target expressions alive to compare registry
lookup with ownership after removal.

- [inputs.jsonl](inputs.jsonl) contains the cases for the future bridge.
- [observations.jsonl](observations.jsonl) contains the native responses.
- [validation.json](validation.json) records the analyzer and replay results.
- [source-inventory.json](source-inventory.json) pins the native source and DLL.
- [Implementation proposal](../symbolic-memory-removal-plan.md) describes the Rust boundary.

Build against the existing pinned Triton release and verify from the Ferriton
root. Use the Visual Studio CMake executable if `cmake` is not on PATH.

```powershell
cmake -S rust/symbolic-memory-removal-planning/native -B rust/symbolic-memory-removal-planning/native-build
cmake --build rust/symbolic-memory-removal-planning/native-build --config Release
python rust/symbolic-memory-removal-planning/verify.py
```
