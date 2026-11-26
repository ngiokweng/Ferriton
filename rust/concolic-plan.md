# Context concolic replay and path inspection

Complete under ADR-129 and `codex-concolic-2026-11-26` following the user's continuation and
capability-sized delivery request (ADR-112).

Acceptance: execute symbolized AArch64, ARM and Thumb callers, retain their
result graphs and paths, change register/memory/free symbolic inputs through
Context, and observe reevaluated expressions, memory and branch predicates.
Include variable/expression lookup and slicing, path ranges/thread queries,
manual push/pop/clear, scoped callback callers and failed-update ordering.
Physical state follows native synchronization rules; reevaluation does not
reexecute the program or automatically choose another concrete path.

Reuse existing binding-free registry, AST and path implementations. Add one
Context module and one verification adapter, with no production crate or new
registry dependency. Preserve exact native observations, source pins and old
recordings. Duplicate-alias lookup order, active lifecycle mutation and solver
queries remain outside the established domain; DOT needs its own equivalence
decision. No source activation or tolerance change.

Impact: new public Context/scoped APIs, callback reentry during input writes,
symbolic register/memory reads and existing path state. Focused public tests
cover independent integer results, all three execution routes, array/aligned
memory, callback failure and nested queries. At integration run all retained
corpora, affected Context/callback/execution gates, workspace fmt/check/Clippy,
tests and debug/release builds, plus new diff/bench/shadow/gate. Retain current
receipts and before-images. Native recording precedes production changes.
