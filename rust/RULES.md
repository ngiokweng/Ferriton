# Port rules

Behavior the port must keep exactly, learned from corrections. Every agent prompt rust-anything writes includes these rules. Edit them by hand, or add one with `rust-anything rules --add`.

- Use a complete module as each migration and delivery unit, porting its related public APIs, internal functions, shared state, callers and integration together; do not create separate per-function or per-API plans, approvals, delivery checkpoints or full regression runs.
- Within an authorized module, continue through internal implementation steps using focused differential checks and affected tests; run the required complete regression, build, diff, bench, shadow and gate checks at the module integration milestone, and report module completion only when they pass.
