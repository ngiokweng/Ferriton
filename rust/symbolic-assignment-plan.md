# Context manual symbolic assignment and ARM consumers

Complete under ADR-131; implemented by `codex-symbolic-assignment-2026-11-26` under the continuation
authorization and ADR-112. Deliver related APIs and callers together.

Acceptance: construct a free input plus five, assign the same retained expression
to a parent register and a memory word, execute ARM32/Thumb/AArch64 load/add/store,
inspect symbolic membership and physical state, then concretize the input bytes.
For input 37 the injected locations are 42 and the result is 84. Include scoped
callback callers, write failures and replacement of the source AST during byte
allocation, with exact native IDs, errors and partial effects.

Add owner/scoped `assign_register_expression`, `assign_memory_expression`,
`is_memory_symbolized` and `is_memory_range_symbolized`; reuse existing production
engines and callback machinery. Memory assignment needs callback-aware descending
byte publication, live-root lookup, raw physical synchronization, aligned caches
and array state. Do not route it through instruction-expression creation.

Native finite corpus: three execution modes, four storage settings, three values,
six assignment/error/wrap actions, eight callback settings and owner/scoped entry.
An independently recorded lifetime supplement checks SSA expiry during SET,
with both architectures, register/memory destinations and folding off/on.
Keep original recordings, generated bindings and historical receipts intact.
No tolerance, known difference, new production dependency or source activation.
Existing solver/LLVM, lifecycle, DOT and target decisions remain in force.

Impact: Context symbolic-state assignment and memory queries, callbacks, shared
registry byte/aligned/array owners and ARM consumers. Focused development checks
use new public assignment tests and native differential cases. Integration runs
affected gates, all retained native/Rust corpora, four shadow modes, workspace
fmt/check/Clippy/tests/debug/release, measured map and bridge-inclusive benchmark.

Primary contracts: [research](research/symbolic-assignment-contracts.md).
