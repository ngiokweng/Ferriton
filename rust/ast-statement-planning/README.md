# Statement and binding AST native planning checkpoint

ADR-023 characterizes ASSERT, COMPOUND, DECLARE, FORALL, LET and STRING before
their Rust implementation. The [plan](../ast-statement-plan.md) and
[source research](../research/ast-statement-operators.md) define one proposed
six-kind extension. This directory contains native observations and future
recording inputs, not a completed Rust port or new gate/diff/benchmark result.

Reproduce from Ferriton using the retained original/native oracle and sibling
source-built rust-anything executable:

```powershell
$statementCmake = 'C:\Program Files (x86)\Microsoft Visual Studio\18\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
& $statementCmake -S rust/ast-statement-planning/native -B rust/ast-statement-planning/native-build `
  "-DTRITON_SOURCE=$((Resolve-Path ../Triton).Path)" `
  "-DTRITON_BUILD=$((Resolve-Path rust/oracle-native/triton-507-build).Path)" `
  "-DTRITON_CAPSTONE_INCLUDE=$((Resolve-Path rust/oracle-native/capstone-507-prefix/include).Path)"
& $statementCmake --build rust/ast-statement-planning/native-build --config Release --parallel
python rust/ast-statement-planning/verify.py
```

`generate_native.py` verifies its predecessor's retained hash, extends its
dispatch with exported native vector/list factory templates, adds length-aware
STRING observations, six-kind search and unsafe-printer guards. It compiles
only observation/transport code and calls the same pinned Triton DLL. Generated
C++ lives under native-build; original code/binaries and prior generators are
untouched. Invalid FORALL binder printing and insufficient-arity printing are
excluded before invoking the native printers, including nested nodes.

`corpus.py` defines 780 explicit scenarios. `original_tests.py` captures three
complete unchanged methods: SMT representation, Python representation and
duplication. Only original architecture fixtures change to AArch64; method
bodies are hash-checked. Native Python calls and 1,032 query observations are
checked against the independent C++ seam over two runs. The original Python
`duplicate()` unrolls references; capture represents it with the seam's `unroll`
operation, preserving the seam's separate normal `duplicate` operation.

`verify.py` passes **783 scenarios**, **39,574 operations per run**, twice
initially and through four more paired sequential histories: **ten exact
executions per scenario**. It retains full outputs, not normalized snapshots.
Coverage observes all ten selected init validation throws, all three DECLARE
printer throw sites and 13 distinct messages, including reused LNOT errors.
There are no known differences or float tolerances.

Cases cover all 512 scalar widths; all six kinds/three printers; all ASCII
controls and UTF-8/combining/emoji/empty/NUL strings; long byte-hash inputs;
contexts/modes/identity; vector/list order/repeated binders; live aliases and
mixed binding/body contexts; raw high caches through LET; partial errors,
copies/unroll/references/search; extra STRING children and ancestor init;
expression replacement suppression; and hash/depth boundaries 511/512/513.
STRING remains depth one even with attached children. FORALL's cached value
is always zero; LET does not substitute aliases; ASSERT/LET are nonlogical.

The [string boundary report](string-boundary.json) adds eight independent
Python/C++ hash/text checks and two explicit embedded-NUL observations. Native
C++ std::string/stream preserves full lengths; the original Python constructor
truncates at NUL. The proposed typed-core contract preserves C++ UTF-8/NUL
payloads, on the current Windows signed-char target. That explicit distinction
and defined zero-width metadata are included in the pending plan approval.
Solver conversion, lifting and invalid UTF-8 are not claimed.

All **7,741 earlier AST cases** match retained and new native seams (879
foundation, 3,227 scalar, 2,081 transform, 1,554 predicate). Audit retains 609
previous artifacts, including all production/configuration/corpus/generated
bindings and previous reports: 605 stay exact at their current paths; four
checkpoint documents are preserved under `before/rust/` before intentional
updates. All 39 source-lock and 15 native inventory hashes match, and the
original worktree remains clean at its pin. See [validation.json](validation.json)
and [coverage.json](coverage.json).

Fresh analyze/map show thirteen ready adapters, twelve existing unchanged
ports and pending `ast_statement.py`. The canonical map at `../PORT_MAP.md`
is updated; historical maps remain intact. Claim
`codex-ast-statement-plan-2026-11-21` is complete. No production Rust source,
manifest/lockfile, prior recording, generated binding, known difference or
tolerance changed. Stop for approval of the concrete six-kind plan before
bridge/record/Rust implementation.
