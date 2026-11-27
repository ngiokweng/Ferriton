# Complete LLVM conversion and simplification

Status: complete, 2026-11-27, under ADR-142. Claim
`codex-llvm-2026-11-27` is closed. The final
[validation receipt](../llvm-integration/validation.json) binds all results
to the final source, recordings, native libraries and built artifacts.

1,481/1,481 new cases and all 345,285 retained cases match independently
executed native/Rust outputs: 346,766 cases across 87 adapters. Gate is
14/14; four shadow modes and eight affected gates pass. All eight
LLVM/Z3/Bitwuzla configurations pass. Workspace fmt/check/Clippy,
1,363 tests and complete Debug/Release builds pass. The 10,306-file
baseline, initial recording prefix and old dependency versions/checksums
are preserved.

The complete corpus benchmark measures 404.044 microseconds native versus
179.918 microseconds Rust per bridge call (2.246x). Warmed successful raw
export, O3 export and O3 reverse subsets measure 5.425x, 3.287x and 2.992x.
These measurements include AST/scenario and bridge work; they have different
case weights and do not establish application performance.

The source revision is `0ff0315021c416995e169334b25eb84f818caaeb`.
The module includes both direct converters, persistent variable/module
state, target-independent O3, stream exports, symbolic-expression exports,
nullable reverse results and owner/scoped ARM Context integration.
The production [LLVM core](../llvm-core/src/backend.rs) reuses the existing
shared AST and Context variable services. It has no Python or original
Triton fallback.

The characterization corpus contains 1,481 exact cases, including 50 actual
calls captured from three enabled original tests. The initial 958 cases
remain an exact byte prefix. Native-only comparisons cover both reverse
constructors, all 21 reverse opcodes, ten predicates, the three recognized
intrinsics, constants, direct values/instructions, name collisions, allocation
errors, persistent forward modules and stream identity/appending. Public
[Context tests](../arm-context-core/tests/llvm.rs) cover ARM32, Thumb and
AArch64 producer/conversion/assignment/consumer programs, changed variable
values, engine guards and scoped calls. All module milestone checks pass.

Use the default-off `llvm` feature on `ferriton-arm-context-core` or
`ferriton-llvm-core`. The production dependency is Inkwell 0.11.0 with the
matching LLVM 20.1.8 SDK. Rust links the dynamic `LLVM-C` C API; the isolated
original reference uses the SDK's MT static libraries. The SDK digest,
resolved CRT/link constraints and compatibility boundaries are documented
in [dependency research](../research/llvm-implementation.md).

The direct Rust APIs are `TritonToLlvm`, `LlvmToTriton`, `LiftingToLlvm`,
`optimize`, `parse_ir`, `lift_to_llvm` and `simplify_ast_via_llvm`.
Context adds `lift_to_llvm`, `lift_expression_to_llvm`,
`simplify_ast_via_llvm` and `simplify_with_backends`, including scoped
forwarding. Reverse conversion and backend-dispatched simplification return
`Result<Option<NodeHandle>, String>` because native AST-only resolution can
return null. The existing simplify API retains its signature.

Dot-source the environment before validation:

```powershell
. rust\llvm-fixtures\dev-env.ps1
python rust\llvm-unit\verify.py
```

The driver keeps the historical verifiers and all prior evidence intact.
It runs native probes, all eight LLVM/Z3/Bitwuzla configurations, locked
offline workspace fmt/check/Clippy/tests/Debug/Release, new build/diff/gate,
four shadow modes, benchmark, affected gates and complete native/Rust replay.
Each successful phase is tied to source hashes and its archived verifier.

Validation targets Windows x64 MSVC and the pinned LLVM release. LLVM's
optimizer remains a native dependency. General control-flow reconstruction,
JIT execution, other platforms and whole-library migration remain outside
this module. Native uninitialized-limb constant reads, nested null/indirect
call dereferences and invalid zero-width LLVM construction have no defined
output contract; isolated observations are retained. No tolerance,
normalization, known difference or recording edit is used.
