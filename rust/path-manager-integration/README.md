# PathManager implementation checkpoint

ADR-031 adds native `PathManager` behavior to the existing shared AST model in
[`ast-foundation-unit/src/port.rs`](../ast-foundation-unit/src/port.rs). The
binding-free `ferriton-ast-foundation-core` compiles that implementation;
`path-manager-unit` is a thin Python verification facade. No second graph or
registry dependency was introduced.

The typed `PathManager` owns its ordered path vector and shares `Modes` and
`AstContext` across copies. It exposes thread and native-compatible range
projections, path-predicate folds, address-reachability candidates, all three
push overloads, pop and clear. The native range boundary quirks, insertion and
candidate order, branch behavior, mode-filter precedence, and exact reachable
errors are preserved. Appending a nonlogical taken predicate succeeds; a later
query that folds it returns the native `LandNode::init()` error. This unit does
not implement SymbolicEngine state, taint propagation, callbacks, instruction
execution, solver/LLVM, or a unified library cutover.

## Verification

The new bridge diff is **278/278** with **12/12 gate checks**. All sixteen
previously ported facades were rebuilt and replayed: **28,543/28,543** exact
retained cases. The eight facades that directly compile the extended shared
AST source account for **11,037** of those cases; their eight gates also pass
**12/12** each. Generated PathManager shadow replay passes **278/278** in
`old`, `shadow`, `new`, and the per-unit original kill-switch mode, with zero
mismatches.

The pinned native planning corpus remains the source of truth: 67 scenarios,
1,514 operations per run and ten identical native observations per scenario;
all 11,037 retained cases passed through the extended native seam. The full
planning evidence, including source and DLL fingerprints, is in
[`path-manager-planning/validation.json`](../path-manager-planning/validation.json).

The bridge-inclusive observation benchmark measured 47,445.35 ns per native
case and 35,835.68 ns per Rust case (**1.32x**). This measures the JSON
observation adapter, not instruction execution or a direct typed API.

Locked workspace fmt, check, clippy with warnings denied, tests (**474 tests**)
and release build pass. The standalone binding-free consumer passes two tests,
formats and lints cleanly, and its release binary completes a 20,000-node
ownership probe on a 256 KiB stack from an empty working directory. All
seventeen facades, including PathManager, replay **28,821/28,821** cases; the
measured adapter map reports **17/17** ports with no source changes since
recording.
See [`validation.json`](validation.json) and [`preservation.json`](preservation.json)
for the recorded results and baseline audit.

## Reproduction

From the Ferriton repository root:

```powershell
$ra = '..\rust-anything\target\debug\rust-anything.exe'
$units = @(
  'aarch64-unit', 'architecture-values-unit', 'arm-operands-unit', 'arm32-unit',
  'ast-array-unit', 'ast-bitvector-unit', 'ast-foundation-unit', 'ast-predicate-unit',
  'ast-statement-unit', 'ast-transform-unit', 'concrete-cpu-unit', 'instruction-unit',
  'modes-unit', 'numeric-unit', 'path-constraint-unit', 'path-manager-unit',
  'symbolic-variable-unit'
)
foreach ($unit in $units) {
  & $ra build "rust/$unit"
  if ($LASTEXITCODE -ne 0) { throw "build failed: $unit" }
  & $ra diff "rust/$unit" --json
  if ($LASTEXITCODE -ne 0) { throw "diff failed: $unit" }
}
$gated = @(
  'ast-foundation-unit', 'ast-bitvector-unit', 'ast-transform-unit',
  'ast-predicate-unit', 'ast-statement-unit', 'ast-array-unit',
  'path-constraint-unit', 'instruction-unit', 'path-manager-unit'
)
foreach ($unit in $gated) {
  & $ra gate "rust/$unit" --json
  if ($LASTEXITCODE -ne 0) { throw "gate failed: $unit" }
}
python rust/path-manager-unit/check_shadow.py
$ra map rust/reference --crates rust --check
python rust/path-manager-integration/verify_preservation.py
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
cargo test --manifest-path rust/path-manager-integration/consumer/Cargo.toml --locked
```

For the binding-free small-stack release probe, build the consumer in release
mode and run `ferriton-path-manager-consumer.exe --small-stack` from an empty
working directory. The exact PathManager native contract and excluded engine
work remain documented in [`path-manager-plan.md`](../path-manager-plan.md).
