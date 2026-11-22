# SymbolicEngine registry implementation

ADR-033 adds `SymbolicRegistry` to the binding-free AST core. The registry owns
independent counters, weak variable and expression tables, and a PathManager.
It shares the existing AST context and modes across copies. Lookups and
snapshots return shared handles, and each copy cleans its own expired entries.
The shared API also covers extension optimization, reference slicing, volatile
removal, expression symbolization, and concrete values for undefined-kind
variables. The Python facade calls the same Rust implementation.
[Shared implementation](../ast-foundation-unit/src/port.rs)

The differential replay matches all 739 new cases and all 28,821 retained
cases. The new unit passes all 12 gate checks and all four shadow modes, with
zero mismatches. The locked workspace passes fmt, check, Clippy, 520 tests and
the release build. The test count includes two integration tests that use the
binding-free API. The native observations remain reproducible and include 528
scenarios replayed ten times plus 11,315 prior cases.
[Validation](validation.json) · [Native observations](../symbolic-registry-planning/validation.json)

The bridge benchmark averaged 138.5 µs for the pinned native observer and
41.3 µs for the Rust observer, a 3.35× speedup across the 739 recorded cases.
These measurements include JSON and the Python bridge.

Run the checks from the repository root.

```powershell
$tool = '../rust-anything/target/debug/rust-anything.exe'
python rust/symbolic-registry-planning/verify.py --replay
& $tool build rust/symbolic-registry-unit
& $tool diff rust/symbolic-registry-unit
& $tool gate rust/symbolic-registry-unit
& $tool bench rust/symbolic-registry-unit --min-ms 1000
& $tool shadow rust/symbolic-registry-unit
python rust/symbolic-registry-unit/check_shadow.py
cargo fmt --all -- --check
cargo check --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --workspace --release --locked
```
