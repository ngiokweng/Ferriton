# SymbolicEngine registry native checkpoint

ADR-032 records the native behavior and the proposed Rust unit. See the
[registry plan](../symbolic-registry-plan.md) for the implementation boundary
and [validation](validation.json) for the recorded results.

| Evidence | Result |
| --- | ---: |
| Native scenarios, each run ten times | 528 |
| Operations per run | 5,964 |
| Independent assertions per run | 4,903 |
| Widths | 1–512 |
| Exact native error messages | 18 |
| Original SymbolicVariable test methods, each run twice | 7 |
| Prior native cases replayed exactly | 11,315/11,315 |
| Invalid transport requests rejected | 10 |
| Prior artifact fingerprints checked | 217 |

The added ownership cases release the last variable-node or expression-reference
owner, release a slicing snapshot, clean expired entries separately in two
engine copies, and check how same-name variables share a context node. A slice
with two distinct expressions of the same ID retains the last handle visited
for that ID. The original Python tests contribute 56 variable factory calls.
The fixture uses AArch64 in place of x86-64 for these metadata-only methods
because the pinned build contains the ARM backends. The raw order and collision
winners come from the separate [unordered probe](unordered-native.json).

Run from the repository root with the pinned Triton build and local
`../rust-anything/target/debug/rust-anything.exe` used by the verifier:

```powershell
$cmake = 'C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
& $cmake -S rust/symbolic-registry-planning/native -B rust/symbolic-registry-planning/native-build `
  "-DTRITON_SOURCE=$((Resolve-Path ../Triton).Path)" `
  "-DTRITON_BUILD=$((Resolve-Path rust/oracle-native/triton-507-build).Path)" `
  "-DTRITON_CAPSTONE_INCLUDE=$((Resolve-Path rust/oracle-native/capstone-507-prefix/include).Path)"
& $cmake --build rust/symbolic-registry-planning/native-build --config Release --parallel
python rust/symbolic-registry-planning/verify.py --replay
```

The replay verifies the saved observations against the original. The approved
Rust implementation and differential verification are recorded in ADR-033.
[Implementation checkpoint](../symbolic-registry-integration/README.md)
