# Comparison, logical and ITE native planning checkpoint

ADR-021 characterizes sixteen proposed kinds without changing production Rust.
The [plan](../ast-predicate-plan.md) and
[source research](../research/ast-predicate-operators.md) define the contract
and implementation checks. Native observations are separate from future
rust-anything differential recordings.

Reproduce from Ferriton with the existing native oracle and sibling patched
rust-anything executable:

```powershell
$cmake = 'C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
& $cmake -S rust/ast-predicate-planning/native -B rust/ast-predicate-planning/native-build `
  "-DTRITON_SOURCE=$((Resolve-Path ../Triton).Path)" `
  "-DTRITON_BUILD=$((Resolve-Path rust/oracle-native/triton-507-build).Path)" `
  "-DTRITON_CAPSTONE_INCLUDE=$((Resolve-Path rust/oracle-native/capstone-507-prefix/include).Path)"
& $cmake --build rust/ast-predicate-planning/native-build --config Release --parallel
python rust/ast-predicate-planning/verify.py
```

The generator verifies its retained predecessor's baseline hash and extends
native dispatch and insufficient-arity printer guards. Extern templates call
exported vector/list logical factories. Every operation calls the pinned DLL;
original sources/binaries and prior generators remain untouched. Generated C++
stays in native-build.

`corpus.py` defines widths, signed extrema, complete small comparisons, truth
tables, overloads/modes/contexts, ITE pre-validation identity, raw high caches,
references, partial mutation/cache copies, ancestor init and all three printers.
`original_tests.py` extends a private retained capture to execute three unchanged
methods twice; only architecture fixtures change. Native Python queries are
checked independently against C++. Solver assertions are unavailable.

`verify.py` runs every scenario twice without normalization, writes complete
`observations.jsonl` and future recording `inputs.jsonl`, and checks selected
errors/copied partial caches. It then runs four more complete sequential paired
replays against the initial exact outputs, totaling ten executions per scenario.
It replays 6,187 old graph cases through both seams
and audits 266 baseline artifacts, a clean pinned original, 39 source-lock and
15 native inventory hashes. The old canonical map is retained byte-for-byte in
`prior-PORT_MAP.md`; every other baseline artifact stays at its existing path.

The completed run passes **1,341/1,341 native scenarios twice**, **174,142
operations per run**, **35 reachable selected init errors** and **37 messages**.
Three unchanged methods run twice with 180 independent Python/C++ query checks.
No normalization, tolerance or known difference is proposed. See
[coverage.json](coverage.json) and [validation.json](validation.json).

The initial combined reference fixture exposed native address-dependent update
progress: a sibling reference might update before another sibling's LNOT threw,
leaving different logical/depth/hash caches. This is outside the established
parent-order contract. The final corpus separates the successful reference-chain
suppression and single-path LNOT failure/recovery observations, using independent
equivalent roots. No output normalization or Rust recording changes were used.

Analyze/map report twelve ready adapters: eleven unchanged ports and the
unported `ast_predicate.py`. The canonical map is regenerated at `rust/PORT_MAP.md`;
historical `reference/rust/PORT_MAP.md` is preserved. Production Rust/manifests/
lockfile, prior recordings/generated bindings and previous reports stay exact.
No fresh Rust gate/diff/benchmark is claimed. Stop for approval before bridging
or implementing this family.
