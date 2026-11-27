# R04 low-level AST graph API

The complete R04 module is implemented in the shared binding-free AST:
`NodeHandle::parents`, `set_parent`, `set_parents`, `remove_parent`,
`set_bitvector_size`, `children_mut`, free `extract_parents`, and public
`AstContext::collect`. Existing graph initialization now uses the public
ancestor traversal. No new production dependency or unsafe code is added.

The mutable children guard exposes the actual vector, including insertion,
replacement, erase, reorder, clear and null-slot growth. As in the native
reference API, raw edits do not update parents, hash, width or evaluation;
callers repair graph links and call `init` explicitly. Release the guard before
calling other methods on its node. Null-child dereference, cycles passed to
initializers, allocator exhaustion and unspecified native parent inventory
order are outside defined parity. Traversal preserves membership, uniqueness
and dependency order; unrelated siblings have no cross-process order contract.
Parents remain weak and repeated parent occurrences share one inventory entry.

Run `rust/context-lea-planning/native-build/venv/Scripts/python.exe
rust/ast-lowlevel-unit/verify.py` from the repository root. The direct C++
observer calls the pinned native APIs hidden by the Python binding. Native
replay repeats all **426** cases twice; rebuilt Rust diff is **426/426**.
The matrix covers widths 1–512, maximum u32 values, repeated edges, expired
parents, set uniqueness, forward/reversed ancestors, shared DAG topology,
stale caches after vector edits, null slots, caught arity errors and recovery,
cached widths outside the usual range, and collection depths 9,999–10,002.
Two adapter tests retain four assertions. Four binding-free consumer tests
cover the public graph APIs, weak-parent cycles and breaking raw child cycles.
All four shadow modes have zero mismatches. The iterative dropper defers weak
parent cleanup when a mutable child guard is active; later parent observation
prunes the expired entry without reborrowing that guard.

The complete bridge benchmark is **47.554 µs native / 62.767 µs Rust**
(**0.758x**, approximately **32% slower**). This scenario workload includes
JSON, graph creation, native C++ observation and bridge overhead; it does not
measure isolated typed AST calls or whole-application speed. No activation is
performed.

The strict v5 gate passes 13 checks and rejects only size: it counts the
29-line Python loader instead of the native implementation it observes.
The unchanged audited size-sources runner passes **12/12**, accounting for
the fingerprinted C++ observer and native AST/Context source. Its byte hashes,
manifest and sources are pinned by `recording-seal.json`. The strict v5
receipt is retained as `gate-strict-v5.json`; its literals, tests and recording
checks remain visible rather than being waived or weakened. The new verifier
retains changed receipts under content-hashed history. Historical source,
recordings and receipts are unchanged.
