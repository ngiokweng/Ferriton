# SymbolicEngine register-state native planning checkpoint

This checkpoint preserves the native-only characterization of the unit. It
does not contain the Rust implementation; its recorded implementation results
are summarized in the [implementation checkpoint](../symbolic-register-unit/README.md).
See the
[register-state proposal](../symbolic-register-plan.md) and
[source research](../research/symbolic-register-contracts.md).

| Evidence | Result |
| --- | ---: |
| Native scenarios, each repeated ten times | 6 |
| Native operations per run | 79 |
| Architectures | AArch64 and ARM32 |
| Exact error messages | 4 distinct messages; 6 observed failures |
| Original test methods, each run twice | 2 |
| Preserved AST/registry native cases replayed | 12,054/12,054 |
| Pinned source lock entries checked | 39 |
| Analyzer adapters with Rust ports at planning time | 18/19 |
| Production Rust changes at planning time | 0 |

The cases cover default and immutable register reads, AST reads, `w0`/`x0` and
`v0`/`q0` alias projection, symbolic variable identity, concrete-state
synchronization, assignment validation order, invalid-register errors, and
single/all-register concretization. Snapshot membership is sorted for
comparison; native unordered-map iteration is not an expectation.

The unchanged native Python tests are
`TestImmutableAArch64Registers.test_immutable` and
`TestSymbolic.test_bind_expr_to_register`, each run twice. The latter uses an
AArch64 context and maps its `rax` access to `x0`; the test body itself is
unchanged. This fixture does not claim x86 execution or solver behavior.

Reproduce from the repository root:

```powershell
$cmake = 'C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
& $cmake -S rust/symbolic-register-planning/native -B rust/symbolic-register-planning/native-build `
  "-DTRITON_SOURCE=$((Resolve-Path ../Triton).Path)" `
  "-DTRITON_BUILD=$((Resolve-Path rust/oracle-native/triton-507-build).Path)" `
  "-DTRITON_CAPSTONE_INCLUDE=$((Resolve-Path rust/oracle-native/capstone-507-prefix/include).Path)"
& $cmake --build rust/symbolic-register-planning/native-build --config Release --parallel
python rust/symbolic-register-planning/verify.py
```

The user approved the proposal and first unit on 2026-11-22. Its bridge,
recording and implementation results are in the
[implementation checkpoint](../symbolic-register-unit/README.md).
