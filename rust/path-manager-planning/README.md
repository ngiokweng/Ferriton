# PathManager native planning checkpoint

This directory records the pinned native characterization for the next single
Rust unit. It does not contain production Rust, a bridge, a Rust diff,
benchmark or gate result.

| Evidence | Result |
| --- | ---: |
| Native scenarios, each repeated ten times | 67 |
| Operations per run | 1,514 |
| Retained AST/path/instruction cases replayed | 11,037/11,037 |
| Exact native source errors observed | 9 messages |
| Unchanged original methods, twice each | 4 |
| Malformed transport requests rejected | 8 |
| Pinned source fingerprints | 27 |
| Preservation baseline artifacts | 3,909 |

The corpus covers ordered storage and copies, thread/range projections, the
predicate fold, address reachability and duplicate candidates, all three push
overloads, mode precedence, instruction/expression filters, zero-width and
nonlogical behavior, pop and clear. The direct PathConstraint overload accepts
a nonlogical predicate; storage succeeds and a later predicate query fails with
the native `LandNode::init(): Must take logical nodes as arguments.` error.

Reproduce from the repository root:

```powershell
$cmake = 'C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
& $cmake -S rust/path-manager-planning/native -B rust/path-manager-planning/native-build `
  "-DTRITON_SOURCE=$((Resolve-Path ../Triton).Path)" `
  "-DTRITON_BUILD=$((Resolve-Path rust/oracle-native/triton-507-build).Path)" `
  "-DTRITON_CAPSTONE_INCLUDE=$((Resolve-Path rust/oracle-native/capstone-507-prefix/include).Path)"
& $cmake --build rust/path-manager-planning/native-build --config Release --parallel
python rust/path-manager-planning/verify.py
```

The verifier writes `coverage.json`, `validation.json`, `source-inventory.json`,
`preservation.json`, the native inputs/observations and the measured
`PORT_MAP.md`. The next action is explicit approval of
`path-manager-plan.md`; only then should a `path-manager-unit` bridge and the
shared `ast-foundation-unit/src/port.rs` implementation begin.
