# Solver contracts and local build

The delivery unit is the entire approved [Solver plan](../solver-plan.md):
engine/model/interface ownership, Z3 and Bitwuzla conversions and queries,
and ARM Context lifecycle and scoped callers. The original implementation is
Triton commit `0ff0315021c416995e169334b25eb84f818caaeb` under
`rust/oracle-native/triton-pinned`. Z3 and Bitwuzla remain native SMT libraries;
their Triton integration is implemented in safe Rust.

## Production interface

`ferriton-solver-core` has no Python or Triton dependency. `SolverInterface`
owns the backend contract; `SolverEngine` selects and owns an implementation.
`SolverModel` retains the existing shared symbolic-variable handle and an
unsigned value truncated to the original 512-bit domain. Clones preserve
shared alias/comment mutations and own their numeric values. Models use
variable IDs as keys; the vector order of multiple models is preserved.

`ferriton-arm-context-core` exposes selection, instance/custom ownership,
validity, model(s), SAT, timeout, memory, evaluation and solver simplification
through both `ArmContext` and its scoped callback view. The existing
symbolic-only `simplify` keeps its contract; `simplify_with_solver` supplies
the solver option. Models operate on the same graph used by execution,
symbolic registers, references, arrays and path constraints.

Both crates default to no SMT backend. Their `z3` and `bitwuzla` Cargo features
are independent. With both enabled, Z3 is selected first; with only Bitwuzla,
Bitwuzla is selected. Native solver-kind numeric discriminants vary with the
enabled features, so callers should use `SolverKind` rather than persist IDs.
An architecture is required before Context Solver calls. Unsupported
selection and null custom replacement preserve the current backend.
Replacing a built-in backend resets its resource parameters. Custom backends
are owned and released once, including displaced Context engine generations.
Repeated live initialization retains displaced owners until Rust Context
destruction, following the existing lifecycle policy. Native leaked-owner
lifetime after Context destruction remains outside the existing alias boundary;
the typed API does not promise to reproduce that native memory leak.

SAT/model status describes the first check, even when model enumeration ends
in UNSAT. Limit zero still checks SAT. A variable-free SAT formula produces
no model entries. Time outputs are actual elapsed milliseconds, measured
separately from deterministic recordings. A nonzero per-call timeout
overrides the configured timeout. Bitwuzla's native Windows memory callback
does not enforce a memory limit; its Unix `/proc/self/status` behavior is
retained in the implementation. Linux execution has not been validated here.

Evaluation concretizes symbolic variables through a built-in backend. Z3
alone supports solver simplification and reconstructs into the original AST
context. A backend installed as Custom retains the native Context restriction
on evaluation/simplification even when its concrete type is Z3. Existing
unsupported quantifier/reverse-conversion errors remain observable.

Native default-model null dereferences are represented by fallible accessors
in the safe facade. Allocator failures, arbitrary foreign null pointers and
previously excluded alias/reentry states remain outside its typed contract.

## Source inventory and evidence

Paths in the first column are below the pinned `src/libtriton/`.

| Original contract | Rust implementation | Characterization |
| --- | --- | --- |
| `engines/solver/solverEngine.cpp`, `solverModel.cpp`, solver headers/enums | `solver-core/src/lib.rs` | Native ownership/model probe; core contracts; four feature configurations |
| `engines/solver/z3/z3Solver.cpp`, `ast/z3/tritonToZ3.cpp` | `solver-core/src/z3_backend.rs` | Exact evaluate/SAT/model/enumeration scenarios, widths 1 through 512, resource probe |
| `ast/z3/z3ToTriton.cpp` | Reverse conversion in `z3_backend.rs` | Symbolic simplification scenarios, shared-variable identity test, preserved unsupported errors |
| `engines/solver/bitwuzla/bitwuzlaSolver.cpp`, `ast/bitwuzla/tritonToBitwuzla.cpp` | `solver-core/src/bitwuzla_backend.rs` | Same conversion families, exact backend-specific models/order/errors, resource probe |
| Solver methods in `context/context.cpp` and lifecycle | `arm-context-core/src/solver.rs`, Context state/lifecycle | Guards, reset/removal/re-init, custom ownership, callback and ARM execution tests |
| Python solver/model bindings and `src/testers/unittests/test_solver.py` | Verification-only `reference/solver.py` and `solver-unit/src/port.rs` | Original XOR constraint, contradiction, model rendering/status and bswap semantics adapted to the approved ARM scope |

Conversion coverage includes arithmetic/bitwise operations, signed and unsigned
division/remainders and comparisons, rotations, byte swaps, extension/extract,
logical operations, concat, conditionals, arrays/select/store, reference DAGs,
variables and constants, quantifiers, LET/STRING errors, and invalid roots.
The observer cannot construct native INTEGER roots through Python; the C++
resource probe and a direct core test cover their backend-specific behavior.
Enumeration cases include one, two and three variables. Native versions,
fresh query contexts, traversal and blocking-clause construction matter to
exact model order; another satisfying assignment is not accepted as a match.
Z3 query snapshots contain temporary conversion metadata, not a second
persistent symbolic graph.

`inputs.py` records 5,012 domain scenarios; the CLI adds 34 generated cases.
The initial 5,046-case recording is retained byte for byte as a prefix.
`extended.py` adds 972 cases and `tail.py` adds eight, yielding 6,026.
Each supplemental input group was observed twice before use. Recordings are
not edited to match Rust. Full retained-corpus replays use their historical
Python 3.14.6 oracle; Solver uses a separate enabled Python 3.12.9 build.
These finite cases support the declared contracts and do not prove every
possible SMT expression or application workload.

## Native pins and build

The validated target is Windows x64 MSVC with Rust/Cargo 1.100.0, Visual Studio 18
2026 Build Tools, Python 3.12.9 and 7-Zip. The repository's already prepared
Capstone 5.0.7 native dependency and pinned Triton checkout are prerequisites.
The manifests declare Rust 1.97 as the minimum; that older compiler was not tested.
The retained solver-disabled oracle and its private Python 3.14.6 stay intact.

| Component | Pin | Integration detail |
| --- | --- | --- |
| Z3 | Native 4.13.3; `z3` 0.25.0, `z3-sys` 0.14.2 | `z3-sys/bindgen` uses the exact 4.13.3 header. Its default generated enum set belongs to a newer Z3 and gives incorrect declaration kinds with this DLL. |
| Bitwuzla | Native and safe Rust binding 0.11.0; `libbitwuzla-sys` 0.11.0 | Official GNU static objects are relinked into a C ABI DLL; an MSVC import library exposes the C exports. |
| Native math/toolchain | w64devkit 2.11.0; GMP 6.3.0-2; MPFR 4.2.1-2 | Used for the local Bitwuzla DLL build; the production Rust code calls the safe binding. |
| Header generation | libclang 18.1.1 | Private build environment below ignored `target/solver-native`. |

Archive URLs and six SHA256 pins are in
[downloads.json](../solver-fixtures/downloads.json). The setup script verifies
them before extraction. Source revision, backend configuration, interpreter,
DLL/header/probe hashes and repeated native resource observations are retained
in [native-build.json](../solver-integration/native-build.json) and
[resource-probe.json](../solver-fixtures/resource-probe.json).
The cached dependency rebuild and both native probes were executed locally;
a clean installation on another machine is not claimed.

From the repository root:

```powershell
py -3.12 rust/solver-fixtures/setup.py --build
. ./rust/solver-fixtures/dev-env.ps1
cargo test -p ferriton-arm-context-core --all-features --locked --offline
```

The setup uses the network for missing archives/Python build packages. Once
inputs are cached, Cargo checks run locked and offline. `dev-env.ps1` selects
matching include/import-library paths and runtime DLLs. Python verification
also uses `python-runtime/sitecustomize.py` to retain Windows DLL-directory
handles. Deployments enabling SMT features must supply the matching native
libraries. Defaults without those features need neither native SMT library.

Z3, Bitwuzla and their safe bindings are MIT licensed; native math dependencies
carry their upstream licensing, including LGPL terms. License copies are in
`solver-fixtures/licenses`. GMP/MPFR source releases are available from
`https://gmplib.org/download/gmp/` and `https://www.mpfr.org/mpfr-4.2.1/`;
the exact MSYS2 package recipes are identified by the pinned archive names.
The local cache is a development build, not a redistribution package.

## Verification tool and milestone

Stock rust-anything 5.0.0 treats the observer's caught nested `raise` as an
unrecorded terminal error, although its result is serialized and recorded.
The isolated [tool patch](../solver-fixtures/caught-raise-tool.patch) supplements
that check with executed-line coverage: the exact original raise file/line
must execute on an unchanged recorded case, and the actual return must equal
the recorded return. An absent/failing probe leaves the gate failing. Four
probe tests reject unexecuted paths, wrong lines and mismatching results.
No original source, expected value, tolerance or known difference is changed.

The six retained adapters use their already audited rust-anything 3.3 runner
from `context-lea-integration`. Its fingerprint and existing patch are checked
before use and recorded in `retained-tool.json`. It counts each historical
manifest's fingerprinted native `size_sources` when applying the unchanged
three-times-plus-50 size budget. Stock 5.0.0 ignores that manifest extension;
using it for those adapters omits the C++ observer and gives a false size failure.
Historical source files, manifests and gate receipts are not rewritten.

Rebuild the independent tool and run the complete module milestone:

```powershell
. ./rust/solver-fixtures/dev-env.ps1
python rust/solver-fixtures/test_trace_errors.py
python rust/solver-fixtures/prepare-tool.py
python rust/solver-unit/verify.py
```

The verifier runs all four feature configurations, workspace fmt/check/Clippy/
tests/debug/release, exact diff/gate, four shadow modes, bridge-inclusive
benchmark, measured map, six affected gates, and native/Rust replays of every
retained adapter. Phases can be resumed with `--phase`; source fingerprints
must agree before the final report accepts their receipts. Historical files,
recordings, dependency versions and receipts are checked against the preserved
baseline. Final measured results are in the module checkpoint and validation
receipt, including any slowdown. Source-language activation is a separate step.

## Final measurements

The complete 6,026-case CLI benchmark averages 3.398 ms native and 3.345 ms
Rust per caller invocation (1.016x). The independent warmed sample below uses
nine selected recorded calls per supported operation at 8/65/512-bit widths,
nine timing rounds with alternating implementation order, and the bridge.
Enumeration samples include multiple variables and multiple models. Every
sample is checked against its unchanged recorded return before timing.

| Backend | Operation | Native ms/call | Rust ms/call | Native/Rust |
| --- | --- | ---: | ---: | ---: |
| Bitwuzla | Evaluate | 1.211 | 0.837 | 1.45x |
| Bitwuzla | Model | 1.533 | 1.165 | 1.32x |
| Bitwuzla | Models | 3.608 | 3.217 | 1.12x |
| Bitwuzla | SAT | 1.270 | 0.899 | 1.41x |
| Z3 | Evaluate | 5.693 | 5.313 | 1.07x |
| Z3 | Model | 6.007 | 5.470 | 1.10x |
| Z3 | Models | 6.578 | 6.357 | 1.03x |
| Z3 | SAT | 3.704 | 3.278 | 1.13x |
| Z3 | Simplify | 3.360 | 6.166 | 0.545x |

Z3 simplification is 1.84x slower for these samples. The safe binding's
synchronized transfer returns a fresh-context result for reconstruction in
the original graph; the implementation prioritizes exact behavior and safe
ownership. These timings do not isolate that transfer's individual cost.
Bitwuzla does not support this simplification API. Cold initialization plus
the first query has a median of about 12.06 ms native and 13.34 ms Rust in
three fresh processes per side, with process wall time recorded separately.
No application performance claim follows from these finite fixtures.

Raw samples, selected case indices, interpreter, script/recording/artifact
hashes are in [bench-workloads.json](../solver-integration/bench-workloads.json).
The [checkpoint](../solver-unit/CHECKPOINT.md) links all final evidence.
