# Scalar bitvector AST native planning checkpoint

ADR-017 completes native evidence and proposes
[one 17-kind graph extension](../ast-bitvector-plan.md). No new production Rust
operator, Rust diff, benchmark or gate is claimed at this checkpoint.

From the Ferriton root on the existing Windows/Python 3.14/MSVC host:

```powershell
$cmake = 'C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
& $cmake -S rust/ast-bitvector-planning/native -B rust/ast-bitvector-planning/native-build `
  "-DTRITON_SOURCE=$((Resolve-Path ../Triton).Path)" `
  "-DTRITON_BUILD=$((Resolve-Path rust/oracle-native/triton-507-build).Path)" `
  "-DTRITON_CAPSTONE_INCLUDE=$((Resolve-Path rust/oracle-native/capstone-507-prefix/include).Path)"
& $cmake --build rust/ast-bitvector-planning/native-build --config Release --parallel
python rust/ast-bitvector-planning/verify.py
```

`generate_native.py` checks the existing foundation transport's exact SHA256
and generates a new copy in `native-build/`. It only adds 17 native factory
dispatches, expands the malformed-printer arity guard and renames the module.
The helper links the existing pinned Triton DLL and fingerprints 15 original
source/header files; it does not rebuild or edit Triton. The generated source
must still equal the generator's output when verification runs.

`corpus.py` reuses the retained workload builder and adds 2,125 explicit
scenarios. `original_tests.py` extends a privately imported retained capture,
adds 12 scenarios from unchanged original methods, and independently compares
Python-native scalar/hash/text/parent-count queries with the C++ helper twice.
Four further unchanged methods contain deferred SX/ZX nodes and run twice
without capture. The original file has no UREM method. Solver assertions do
not run on this solver-disabled build; these are characterization results.

`verify.py` writes `inputs.jsonl` for rust-anything record after approval and
`observations.jsonl` with exact native results. All 2,137 scenarios run twice:
125,431 operations per corpus, all 512 widths for each of the 17 kinds, all
three representations and 31 reachable selected operator-init errors.
`coverage.json` lists every selected native error branch and its observed or
excluded disposition. There is no noise normalization, float tolerance or
known-difference exception. Raw parent order is not an observation.

The verifier also revalidates all 879 retained foundation observations against
both native seams, checks 150 baseline artifacts and 39 prior source hashes,
and confirms the original worktree is clean at its pin. All nine existing
ports have unchanged upstream recordings; the new adapter is pending.
The current generated tool map is published at `rust/PORT_MAP.md`, preserving
the historical `reference/rust/PORT_MAP.md` baseline file. Prior Rust gate
results remain historical; production Rust and manifests are unchanged.

The [plan](../ast-bitvector-plan.md) defines the next implementation's shared
graph source, verification facade, raw numeric cache boundary, required gates,
plain consumer, small-stack checks and checkpoint. Approval precedes bridging
or implementing this new family.
