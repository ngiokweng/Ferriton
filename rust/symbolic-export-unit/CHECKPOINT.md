# Symbolic program Python/SMT export

Complete under `codex-symbolic-export-2026-11-25` and ADR-127.

One capability delivers sorted SSA dependencies, transitive symbolic-variable
declarations, Python array declarations, complete native helper definitions,
comments/disassembly and SMT conjunct assertions. It includes public owner and
callback-scoped `lift_to_python` / `lift_to_smt` callers and complete AArch64,
ARM32 and Thumb program workloads. Production behavior lives in the existing
binding-free AST and Context cores; one verification package is added, with no
new production crate, registry dependency, unsafe code or source activation.

All 2,774 recorded cases match and gate passes 12/12. Four shadow modes have
zero mismatches. All 72 retained native/Rust corpora freshly match 293,734 cases.
The final rebuilt Rust replay matches all 296,508 cases across 73 adapters,
bound to final source and DLL hashes. Eight affected graph/execution gates pass.
Workspace fmt, locked offline
all-target check, warnings-denied Clippy, 1,209 tests and debug/release builds pass.

Five public Rust tests and three graph test definitions cover all three ARM
program routes, scoped callbacks, error priority, representation restoration,
duplicate conjuncts, forward references, metadata with NUL, dependency order and
20,001 expression references on a 256 KiB stack. A verification transport test
is included. Executed emitted Python passes 32 independent width-boundary
integer checks and 36 ARM program checks. The runnable public example also
produces the independently expected result 3 for input 37.

Full C++ export fixtures measure 540.111 us native versus 50.267 us Rust
(10.74x), including graph/program construction, three exports, JSON and the
verification bridge. This does not establish application or isolated-export speed.

The first 1,375 cases remain an exact byte prefix. They characterize the native
Python binding, whose SMT argument parser rejects a third argument. The
supplement adds 1,399 separately recorded C++ cases through a new length-aware
observer linked to the unchanged pinned library. It covers all SMT flags,
null-expression priority, native errors/mode changes and full comment/disassembly
strings containing NUL. Each native corpus was repeated twice. No expected
output, known difference, tolerance or historical gate waiver was introduced.

The finite input domain contains 97 graph/program fixtures plus two C++ null
scenarios, all three starting representations, both comment/assertion flags,
repeated Python/SMT/Python exports and generated invalid requests. Graph
construction through the Python binding retains that binding's alias/comment
NUL truncation; marked C++ metadata fixtures preserve their full lengths.
Raw native aliases/comments can produce invalid Python/SMT, and native assertion
mode removes the greatest expression ID even for forward references. These
source behaviors are retained. No cross-context all-graph or solver-validity
claim is made.

DOT embeds native pointer addresses and persistent lifter state. Its equivalence
policy remains open; solver/LLVM, lifecycle aliases and release-target decisions
retain their existing boundaries. Native ARM handler routing remains complete
within ADR-126's finite-form and native-source limits. Whole-library migration
is incomplete.

[Plan](../symbolic-export-plan.md) |
[Validation](../symbolic-export-integration/validation.json) |
[Contracts](../research/symbolic-trace-export-contracts.md) |
[Gate](../symbolic-export-integration/gate.json) |
[Coverage](../symbolic-export-integration/coverage.json) |
[Retained corpus](../symbolic-export-integration/retained.json) |
[Final Rust replay](../symbolic-export-integration/final-rust-replay.json) |
[Affected gates](../symbolic-export-integration/affected-gates.json) |
[Preservation](../symbolic-export-integration/preservation.json) |
[Measured map](../symbolic-export-integration/PORT_MAP.md) |
[Public Rust tests](../arm-context-core/tests/symbolic_export.rs) |
[Public example](../arm-context-core/examples/export_trace.rs).

Run the example without Python or the native oracle:

```powershell
cargo run -p ferriton-arm-context-core --example export_trace --locked --offline
cargo run -p ferriton-arm-context-core --example export_trace --locked --offline -- smt
```

The retained CPython 3.14.6 runtime reproduces validation:

```powershell
$exportPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
& $exportPython rust/symbolic-export-fixtures/build_native.py
& $exportPython rust/symbolic-export-unit/verify.py
```

The verifier supports isolated `--phase` runs. Existing native recordings are
immutable; the two recording scripts intentionally refuse to overwrite their seals.
