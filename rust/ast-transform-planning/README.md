# Bitvector transform native planning checkpoint

ADR-019 prepares [one seven-kind extension](../ast-transform-plan.md): BSWAP,
BVROL, BVROR, CONCAT, EXTRACT, SX and ZX. This checkpoint changes native/Python
observation infrastructure and documentation. No production Rust or Rust
gate/diff/benchmark result is introduced.

Run from Ferriton's root on the existing Windows/Python 3.14/MSVC host:

```powershell
$cmake = 'C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
& $cmake -S rust/ast-transform-planning/native -B rust/ast-transform-planning/native-build `
  "-DTRITON_SOURCE=$((Resolve-Path ../Triton).Path)" `
  "-DTRITON_BUILD=$((Resolve-Path rust/oracle-native/triton-507-build).Path)" `
  "-DTRITON_CAPSTONE_INCLUDE=$((Resolve-Path rust/oracle-native/capstone-507-prefix/include).Path)"
& $cmake --build rust/ast-transform-planning/native-build --config Release --parallel
python rust/ast-transform-planning/verify.py
```

The generator verifies the retained observation generator's baseline hash and
extends its dispatch. The native helper calls the pinned Triton DLL for every
operation and fingerprints 15 original files. Explicit extern-template
declarations call the DLL's exported vector/list concat instances: local
instantiation would need its unexported private simplifier. No original source
or binary is rebuilt or edited. Generated C++ stays in `native-build/`.

`corpus.py` builds width, overload, mode, identity, raw-cache, mutation, printer,
reference and context workloads. `original_tests.py` privately extends the
retained capture and executes twenty unchanged original test methods twice,
with only architecture fixtures changed to AArch64. It contributes 2,815
operations per captured corpus and 3,192 independent native Python vs C++ query
checks across both runs. Native solver assertions do not run on this build.
Rotation mode construction is covered explicitly because the original tests
toggle it after creating nodes.

`verify.py` runs every workload twice without normalization and writes
`inputs.jsonl` and complete `observations.jsonl` for review. Inputs are ready
for rust-anything recording after implementation approval; they are not yet
Rust differential cases. `coverage.json` inventories thirteen reachable
selected init errors, plus generic child/INTEGER and nested signed-modulo
errors. Arrays/allocation branches are explicitly deferred. All seven kinds
have verified hash-level 511/512/513 observations, including duplication; no
new 20,000-depth native lifetime claim is made.

The completed run passes **1,870/1,870 native scenarios twice**, with **75,817
operations per run** and 17 distinct native errors. There is no normalization,
float tolerance or known difference. [validation.json](validation.json) holds
the counts, source/baseline audit and this checkpoint's artifact hashes.

The verifier replays all 879 foundation and 3,227 scalar observations through
the new and retained native seams, audits 180 baseline artifacts and 39 original
source hashes, and confirms a clean pinned original. It reruns analyze/map and
publishes the canonical `rust/PORT_MAP.md` with ten unchanged ports and one
pending adapter. It preserves the historical `reference/rust/PORT_MAP.md`.

The [plan](../ast-transform-plan.md) defines the raw cache and wrapped-positive
width domain, single shared implementation, exact gates, consumer/small-stack,
shadow and workspace checks. Stop after planning and obtain approval before
bridging or implementing the seven kinds in Rust.
