# ARRAY/SELECT/STORE native characterization checkpoint

This directory preserves native-only characterization for the ARRAY/SELECT/STORE
family. The approved implementation is complete; see the
[implementation checkpoint](../ast-array-integration/README.md). The native
behavior contract and source risks are in [ast-array-plan.md](../ast-array-plan.md).

`generate_native.py` extends the retained C++ observation seam and then links
only to the existing pinned Triton library. The new cases include exact sparse
memory and Store snapshots, index types, value caches, declarations, printers,
parent/error recovery, traversal and all recorded error messages. The oracle
does not simulate solver, LLVM or execution-engine behavior.

The analyzer snapshot contains fourteen ready adapters; the new
`rust/reference/ast_array.py` is third in its `start_here` list after numeric
and concrete CPU. New and retained native observations pass:

| Evidence | Result |
| --- | ---: |
| New scenarios | 105 |
| Operations per run | 1,072 |
| Identical native runs per scenario | 10 |
| Distinct recorded native error messages | 11 |
| Retained exact AST cases | 8,735/8,735 |
| Existing original-source lock hashes | 39 verified |
| AST C++ source fingerprints | 15 verified |

Reproduce from the Ferriton root:

```powershell
$cmake = 'C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
& $cmake -S rust/ast-array-planning/native -B rust/ast-array-planning/native-build `
  "-DTRITON_SOURCE=$((Resolve-Path ../Triton).Path)" `
  "-DTRITON_BUILD=$((Resolve-Path rust/oracle-native/triton-507-build).Path)" `
  "-DTRITON_CAPSTONE_INCLUDE=$((Resolve-Path rust/oracle-native/capstone-507-prefix/include).Path)"
& $cmake --build rust/ast-array-planning/native-build --config Release --parallel
python rust/ast-array-planning/verify.py
```

`verify.py` also replays every previous foundation, scalar, transform, predicate
and statement input against its original pinned behavior. Exact inputs/results
remain in `inputs.jsonl` and `observations.jsonl`. Source hashes,
the analyzer output and measured coverage remain in this directory. These
native-only results are neither a Rust diff/gate nor approval to port the unit.
