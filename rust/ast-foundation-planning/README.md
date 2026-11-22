# Native AST/reference adapter and coverage checkpoint

Historical ADR-015 planning evidence. The bounded Rust implementation completed under ADR-016;
see [the unit checkpoint](../ast-foundation-unit/README.md) for its diff, gate, consumer,
benchmark, and final validation results.

Read [the proposed implementation plan](../ast-foundation-plan.md) and
[validation.json](validation.json). This checkpoint adds a native observation
seam and reproducible workloads. It contains no Rust graph implementation,
rust-anything cases.jsonl, new gate, differential result or benchmark.

From the Ferriton root on this Windows host:

```powershell
$cmake = 'C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
& $cmake -S rust/ast-foundation-planning/native -B rust/ast-foundation-planning/native-build `
  "-DTRITON_SOURCE=$((Resolve-Path ../Triton).Path)" `
  "-DTRITON_BUILD=$((Resolve-Path rust/oracle-native/triton-507-build).Path)" `
  "-DTRITON_CAPSTONE_INCLUDE=$((Resolve-Path rust/oracle-native/capstone-507-prefix/include).Path)"
& $cmake --build rust/ast-foundation-planning/native-build --config Release --parallel
python rust/ast-foundation-planning/verify.py
```

The helper links the existing pinned Triton DLL and fingerprints 15 original
sources/headers. It does not rebuild or edit Triton. Python 3.14 and native
development headers/libraries are required, as in the existing helpers.
The verifier uses the same existing source-built sibling rust-anything as
ADR-014. It also reuses the prior design checkpoint's built lifetime executable
after checking the generated source's exact six fixture substitutions.

`corpus.py` generates the explicit workloads; `original_tests.py` captures six
unchanged original test method bodies through the real Python native API and
independently checks its observations against the C++ seam. Only architecture
fixture tokens change to AArch64. The original arithmetic helper does not
execute solver assertions on this solver-disabled build. Eight further native
MemoryAccess methods run twice without capture.

`inputs.jsonl` is ready for rust-anything record after approval/bridge creation.
`observations.jsonl` stores the request, case name and exact native result.
All 662 scenarios (12,916 operations) run twice without normalization. The
coverage report lists all 32 observed native errors and selected-function source
branches, including exclusions. Labelled parent relations and counts are
observed directly; raw native pointer-dependent vector order is not compared.

The 60 isolated depth probes each run twice. The 64 MiB-stack executable passes
48 tests, including anchor boundaries up to level 20,001, while six of twelve
256 KiB-stack tests overflow at level 10,001. The exact exit codes and partial
output are saved; failures are not erased or treated as required Rust behavior.
Cycles, null setAst and unsupported node families are outside the planned input
domain. Deep output uses byte lengths/FNV1a digests; ordinary printer cases keep
complete strings. The native six-test allocation/lifetime suite passes twice.

The preservation baseline covers 169 prior artifacts at the ADR-014 state;
all are unchanged. All 39 prior source hashes match the clean pinned checkout.
The new port map measures eight unchanged ports and one pending adapter; it
does not inventory the unported C++ engine. Historical integration scripts that
expect exactly eight adapter files describe their historical checkpoint.
Their old evidence remains intact. No production Rust source changed, so prior
gates/workspace tests are retained historical results and are not claimed as
fresh validation of this adapter.
