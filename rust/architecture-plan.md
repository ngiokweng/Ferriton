# Remaining ARM architecture dependency plan

Pinned original: sibling Triton commit `0ff0315021c416995e169334b25eb84f818caaeb`.

| Order | Unit | State / dependencies |
| --- | --- | --- |
| Completed | AArch64 CPU/register/disassembly | `aarch64-unit`, 201 recorded scenarios |
| Completed | ARM32 CPU/register/disassembly | `arm32-unit`, 802 recorded scenarios |
| Completed, wave 0 | Shared `ArmOperandProperties` | `arm-operands-unit`; 1,815/1,815 cases, gate 12/12 |
| Completed, wave 1 | Adopt shared properties in decoder conversions | [Checkpoint](decoder-properties/README.md): AArch64 201/201, ARM32 802/802, shared 1,815/1,815; three gates 12/12 |
| Completed, execution wave 0a | SymbolicVariable metadata | [Checkpoint](symbolic-variable-unit/README.md): 2,392/2,392 cases, gate 12/12; no engine factory or instruction execution is implied. |
| Completed, execution wave 0b | Modes flag storage | [Checkpoint](modes-unit/README.md): all 12 modes, 4,096 subsets, 4,707/4,707 cases, gate 12/12; mode-dependent engine effects remain open. |
| Completed, wave 1 numeric values | 1..512-bit arithmetic | [Checkpoint](numeric-unit/README.md): 3,409/3,409 cases, gate 12/12. |
| Completed, wave 1 CPU integration | Plain AArch64/ARM32 library targets | [Checkpoint](cpu-integration/README.md): one consumer links both without Python entry points, three gates 12/12, workspace 48/48; shared range/register/immediate types remain open. |
| Completed, wave 1 architecture values | BitsVector, Register, Immediate | [Checkpoint](architecture-values-unit/README.md): 2,049/2,049 cases, gate 12/12, workspace 53/53; binding-free extraction and typed CPU metadata boundary remain open. |
| Completed, wave 1 typed metadata | Binding-free values and both CPU RegisterSource implementations | [Checkpoint](value-integration/README.md): 1,038 native observations, four gates 12/12, workspace 57/57; subsequently followed by ADR-012's concrete facade. |
| Completed, wave 1 concrete facade | Typed CPU state and decoder snapshots | [Checkpoint](concrete-cpu-unit/README.md), ADR-012: 2,131 cases, gate 12/12 and 64 workspace tests. |
| Completed design, leaf integration and foundation adapter | AST/expression ownership and binding-free semantics leaves | [Design](ast-plan.md), ADR-013; [ADR-014 integration](semantics-leaves-integration/README.md): three plain targets, 10,508 cases, three gates 12/12, workspace 68/68. [ADR-015 foundation plan](ast-foundation-plan.md): 662 native scenarios twice; its bounded Rust graph implementation awaits approval. |
| Completed, all 52 non-array kinds in one shared graph | Foundation, scalar bitvectors, transforms, comparisons/logical/ITE and statements/bindings | ADR-016/018/020/022/024; [latest checkpoint](ast-statement-integration/README.md): 994 new exact cases, six gates 12/12, pure consumer, 222 workspace tests; ARRAY/SELECT/STORE remain open. |
| Scope and plan accepted; engines/execution open | ARM32/AArch64 instruction execution | [ADR-005/006/007](DECISIONS.md) include required AST/symbolic/taint/path dependencies. [Detailed plan](semantics-plan.md): shared architecture type contracts follow numeric values and plain CPU integration. |

The rust-anything analyzer supports C but not C++ classes. As with the completed CPU units, analyze and bridge a thin Python adapter to the original C++ class; do not claim that the adapter dependency graph maps all of Triton. The original `triton` dependency is intentionally the characterization oracle, not a replacement runtime dependency. This unit needs no substitute crate: fixed-width integers, `Clone`, and strings are in Rust's standard library. The temporary verification bridge reuses PyO3 and serde_json from the existing workspace.

No UI/keep units apply to this slice. The user has now selected preserving full ARM execution semantics and expanding its engine dependency scope (ADR-005). `arm32Semantics.cpp:126-143` and the AArch64 constructor establish the required engine interfaces. The old scope boundary is resolved; the remaining work is the concrete implementation plan and per-unit checkpoints in [semantics-plan.md](semantics-plan.md).

## Risks to read before porting

- `../Triton/src/libtriton/arch/arm/armOperandProperties.cpp:19-54`: every field must be initialized and copied, including independent immediate/register shift storage and vector index -1.
- `:99-122`: VAS sizes are **bytes**, including `1Q` returning 8 despite a 128-bit lane description. Preserve this quirk.
- `:138-152`: enum errors leave the old field intact; enum zero is valid.
- `:159-191`: extension uses unsigned 32-bit subtraction and writes the result **before** validating it. An exception can leave a wrapped or otherwise invalid extension size. Error precedence matters.
- `../Triton/src/libtriton/includes/triton/archEnums.hpp:133-162,188-206`: match Triton's enum IDs, not Capstone's.
- `../Triton/src/libtriton/includes/triton/armOperandProperties.hpp:42-143`: two shift-value setter overloads must remain separate operations; subtraction and vector index are independent.

The shared value type and its decoder integration reached their checkpoints. Both decoders use the same verified implementation through `ferriton-arm-operands-core`, a binding-free library target. Instruction-execution dependency research and plan are approved, and the first SymbolicVariable leaf has passed gate. Do not infer instruction execution support from passing this finite differential corpus.
