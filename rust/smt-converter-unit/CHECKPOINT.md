# Public SMT converter interfaces (R03)

The complete direct converter capability is delivered in the existing binding-free
`ferriton-solver-core`. `TritonToZ3` returns directly composable `z3::ast::Dynamic`,
retains mutable `symbols` and `variables`, and defaults to concrete evaluation.
`Z3ToTriton` retains a shared AST context and reconstructs backend applications,
reusing registered symbolic-variable owners. `TritonToBitwuzla` borrows one term
manager, returns `Option<Term>` for native null integer metadata, and retains
term-to-variable and ordered bitvector-sort inventories. Both feature-gated safe
backend crates are re-exported so applications can compose and solve those terms.

The existing Solver implementations use the same conversion logic. Persistent
inventories, failed-conversion state, symbolic variable identity and native
error diagnostics are retained. Bitwuzla recomputes graph terms on each call while
reusing symbolic variable terms; eval mode observes subsequent concrete updates.
Z3 uses the maintained binding's active thread-local context and retains its
owner. Returned backend terms retain their safe binding ownership after converter
drop. Use a converter in the backend context where it was constructed; changing
the active context returns a diagnostic rather than mixing incompatible owners.

The native C++ Z3 constructor selects SMT-LIB2-compliant printing. The Rust binding
omits that setter; one private `z3_print.rs` function calls
`Z3_set_ast_print_mode` using the safe Context's live public handle, with an
explicit SAFETY comment and a narrowly scoped expected unsafe lint. The remainder
of solver-core denies unsafe code. This selects printing for the shared thread-local
backend context; it does not modify formulas. The binding also omits indexed
rotate constructors, so a fixed parsed operator template is substituted with the
original operand object; user expressions are never serialized/reparsed.

[Exact differential](../smt-converter-integration/diff.json) matches **958/958**
recorded requests. The corpus contains 920 intentional fixtures plus generated
transport traps: both backends/evaluation flags, widths 1/7/8/16/31/32/64/65/128/
256/511/512, zero/one/all-ones/42 values, all native forward scalar operations,
logical/quantified/array nodes, references, unsupported nodes and persistent reuse.
Each fixture invokes multiple conversions, observes backend terms and Z3 reverse
results, and records retained variables and Bitwuzla sorts. The immutable native
[source/artifact/corpus seal](../smt-converter-integration/native-source.json)
records two complete successful native replays plus the original six converter
headers/sources, observer DLL/source, native backend libraries and runtime.
The initial recording remains unchanged.

The audited source-aware rust-anything 3.3 gate passes **12/12**. The strict 5.0
initial gate independently passed 13 checks; its sole failure divided 247 Rust
transport lines by the 30-line Python wrapper while excluding the actual C++
observer/converter implementation. The new manifest names those actual sources
in `size_sources`; the unchanged audited runner checks the same 3x budget against
942 source lines. Both gate outputs and tool SHA256s are retained; no expected
output, tolerance, known difference or size-budget exception is added. Seven
[public consumer tests](../solver-core/tests/converters.rs) cover backend term
composition, retained metadata/owners, default evaluation and updates, symbols,
reverse external operations/native errors and Bitwuzla null metadata.

All four [shadow modes](../smt-converter-integration/shadows.json) pass all 958
cases with zero mismatches. The complete bridge fixture
[benchmark](../smt-converter-integration/bench.json) measures native **3.206052 ms**
versus Rust **0.331378 ms**, **9.675x** in this run. This includes graph construction,
multiple conversions, formatting, observations and bridge overhead. Native forward
Z3 converters create private contexts; Rust uses its safe binding's retained
thread-local context. These context/warmup differences and fixture weights mean
this is not an isolated-conversion or application-wide speed claim.

This milestone targets Windows x64 MSVC with the existing Z3 4.13.3 and Bitwuzla
0.11.0 libraries. It does not expand native operator support, arbitrary metadata
byte domains, platform support or whole-library completeness. Joint retained
regression, feature matrix and workspace receipts are linked from the
[R01–R03 integration checkpoint](../migration-audit-r1-r3/CHECKPOINT.md) and
passing [joint acceptance](../migration-audit-r1-r3/validation.json).

Reproduce from the repository root:

```powershell
. rust/solver-fixtures/dev-env.ps1
python rust/smt-converter-fixtures/build_native.py --build
python rust/smt-converter-unit/verify.py --phase unit
python rust/smt-converter-unit/verify.py --phase bench
python rust/smt-converter-unit/verify.py --phase report
cargo test -p ferriton-solver-core --features z3,bitwuzla --test converters --locked --offline
```

The native build script refuses to replace a differing existing seal. Native
build artifacts must remain identical while the joint audit verifier is running.

[Local validation](../smt-converter-integration/validation.json) |
[Native source/recording](../smt-converter-integration/native-source.json) |
[Audited gate](../smt-converter-integration/gate.json) |
[Strict initial gate](../smt-converter-integration/gate-strict-initial.json).
