# PathConstraint native planning checkpoint

This directory characterizes the real native `PathConstraint` value object
before a Rust implementation. See the [single-unit plan](../path-constraint-plan.md)
and [source research](../research/path-constraint-contracts.md).

`generate_native.py` extends the retained AST observation seam and links to the
existing pinned Triton DLL. It calls actual constructors, assignment, append,
getters and setters; it adds no branch-selection or AST implementation. The
thin Python adapter is `../reference/path_constraint.py`.

Measured results:

| Check | Result |
| --- | ---: |
| New native scenarios | 662 |
| Operations per run | 8,270 |
| Identical executions per scenario | 10 |
| Predicate AST kinds, each in all three representations | 55 |
| Exact native error sites/messages reached | 5 |
| Unchanged original getter methods, each run twice | 5 |
| Retained AST cases, exact native replay | 8,901/8,901 |
| Existing original-source lock hashes | 39 |
| Compiled AST/path source fingerprints | 17 |
| Additional wrapper/test/downstream-source hashes | 4 |
| Prior artifact baseline entries | 793 |

`inputs.jsonl` contains rust-anything input calls, not an implementation's
recording; `observations.jsonl` retains exact native outputs. `coverage.json`
and `original-tests.json` state the tested contract and documented replacement
fixture for the five original methods. Constructor/copy/null and lifetime
coverage comes from the new native corpus. The full original test suite and
x86 `setUp` are not claimed.

Reproduce from the Ferriton root:

```powershell
$cmake = 'C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
& $cmake -S rust/path-constraint-planning/native -B rust/path-constraint-planning/native-build `
  "-DTRITON_SOURCE=$((Resolve-Path ../Triton).Path)" `
  "-DTRITON_BUILD=$((Resolve-Path rust/oracle-native/triton-507-build).Path)" `
  "-DTRITON_CAPSTONE_INCLUDE=$((Resolve-Path rust/oracle-native/capstone-507-prefix/include).Path)"
& $cmake --build rust/path-constraint-planning/native-build --config Release --parallel
python rust/path-constraint-planning/verify.py
```

`verify.py` checks the pinned commit, clean original worktree, retained DLL,
source fingerprints, exact native repetitions, independent contract assertions,
original method bodies, old AST corpora, measured map and prior artifact hashes.
Production Rust, manifests, lockfiles, generated bindings and existing recordings
remain unchanged. Only planning/index documents are permitted baseline changes.

This checkpoint has no Rust bridge, port, fresh Rust diff/gate or benchmark.
The incoming size-ratio-only gate findings remain recorded in the implementation
plan; no check is silently waived. Implementation awaits approval of that plan.
