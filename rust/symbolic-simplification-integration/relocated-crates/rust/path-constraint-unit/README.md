# ferriton-path-constraint

Verification bridge for native PathConstraint behavior, scaffolded with PyO3 by
rust-anything. The one production implementation lives in
`../ast-foundation-unit/src/port.rs`; this crate's `src/port.rs` compiles it as a
thin facade. Pure Rust consumers use `ferriton-ast-foundation-core` directly.

## Functions

- `scenario` (`path_constraint.py:21`)

See the [ADR-027 checkpoint](../path-constraint-integration/README.md),
[validation](../path-constraint-integration/validation.json) and approved
[native plan](../path-constraint-plan.md). `cases.jsonl` was recorded from the
pinned native oracle before implementation and includes original getter calls
captured with the documented replacement fixture.

## Verification

```sh
python rust/path-constraint-integration/verify.py --checks all
```
