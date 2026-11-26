# Context engine lifecycle and reusable analysis sessions

Complete under ADR-134; implemented by `codex-engine-lifecycle-2026-11-26` under the user's continuation,
ADR-112 and ADR-134. One capability covers explicit removal/reinitialization,
reset, AST representation controls, retained graphs and an executable second
analysis on the same physical ARM CPU. Reuse existing production cores.

Acceptance: compute input 37 + 5 on AArch64, ARM and Thumb; retain its graph;
remove engines while preserving CPU/memory/modes/callbacks; observe native
engine guard errors and physical writes committed before those errors;
initialize fresh engines on the retained CPU and execute the next program.
Direct initialization preserves the AST context; removal replaces it. Reset
also clears physical state, callbacks and modes. Include owner and scoped
concrete-callback callers, repeated removal, unconfigured contexts, fresh IDs,
old variable nodes, representation changes and independent retained graphs.

Impact: Context's shared CPU/engine ownership, all physical reads/writes,
metadata, disassembly, concrete-state transplant and every engine guard.
Develop against focused lifecycle tests and native characterization. At the
integration milestone run all retained native/Rust corpora, affected gates,
four shadow modes, workspace fmt/check/Clippy/tests/debug/release, dependency
audit, measured port map and bridge-inclusive benchmark. Preserve historical
sources, cases, generated bindings and receipts; bind final validation to
current source/recording/DLL hashes.

Native processing with a null IR pointer, engine destruction inside a suspended
symbolic engine call, allocation failure, leaked-pointer identities and arbitrary
native destructor aliases remain outside the defined observation domain.
Rust keeps existing guarded errors rather than dereferencing missing engines.
Solver/LLVM inclusion, DOT equality, activation and new targets are unchanged.
