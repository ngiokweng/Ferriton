# Complete ARM IR-builder module (ADR-138)

Complete under ADR-138; claim: `codex-ir-builder-2026-11-26`, under ADR-137 and the user's continuation.
This is one module delivery, including its callers and internal collection helpers.

| Native contract | Rust coverage and work in this module |
| --- | --- |
| Constructor/destructor, `irBuilder.cpp:25-59` | Existing Context engine installation/removal owns both ISA routes and engines. Add a borrowed `IrBuilder` facade: Rust references and existing configuration guards replace nullable constructor dependencies; dropping a view leaves Context ownership intact. Null raw pointers, injected allocation failure and x86/RISC-V are outside the accepted typed ARM contract. |
| `buildSemantics(Instruction&)`, `:62-110` | Retain current ARM dispatch and fault behavior; share LEA preparation followed by the newly separable native pre/post phases. Existing handler/form limits remain explicit. |
| `buildSemantics(BasicBlock&)`, `:113-130` | Expose the same existing stored-order loop through the builder; retain first fault and branch-before-next error with partial state. |
| `preIrInit`, `:133-151` | Expose owner/scoped and builder methods. Clear expressions and all five effect sets before optional PC read. Do not initialize operand LEAs, alter PC, reset taint or change condition metadata. |
| `postIrInit`, `:154-227` | Expose owner/scoped and builder methods; retain sticky taint, ONLY_ON_SYMBOLIZED precedence, ONLY_ON_TAINTED, registry removals and garbage collection. |
| `removeSymbolicExpressions`, `collectNodes`, `collectUnsymbolizedNodes`, `:230-274` | Existing shared postprocessing; characterize all effect classes, memory LEAs, retained expressions and repeat calls together. |
| Context/scoped consumers | Custom register/memory expression construction between pre/post, followed by normal execution on AArch64, ARM and Thumb; callback reentry and failures use the actual owner. |

Native sources: `oracle-native/triton-pinned/src/libtriton/{includes/triton/irBuilder.hpp,arch/irBuilder.cpp}`.
Production: `arm-context-core/src/{execution.rs,ir_builder.rs,lib.rs}`; no new production crate or dependency.
The PyO3 adapter is one verification seam for the whole module.

Characterize the pinned original before production edits. Cover address fallback,
pre-clear ordering, unchanged LEA, all post modes, symbolic/concrete and tainted
effects, repeated pre/post, callback failures/reentry, prepared single/block builds,
decode consumers and missing-engine guards. Compare complete ordered observations;
never change native expected results to accommodate the port.

Development checks include the new public module tests and affected IR/NOP,
execution, callback, expression-allocation and lifecycle tests/differential corpora.
The module integration milestone requires all retained native/Rust corpora,
affected gates (IR/NOP, representative execution, lifecycle, callbacks, instruction
expression/memory, AST retention), four shadows, workspace fmt/check/Clippy/tests,
debug/release builds, measured map and bridge-inclusive benchmark. Required gates
must pass; finite recorded form coverage does not prove arbitrary ISA equivalence.

All in-scope inventory rows above are complete. See [checkpoint](ir-builder-unit/CHECKPOINT.md) for source-bound validation and remaining compatibility boundaries.
