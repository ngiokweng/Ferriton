# Glossary

| Triton term | Meaning | Rust name |
| --- | --- | --- |
| AArch64 CPU | Concrete AArch64 register and memory state | `Aarch64Cpu` |
| Register | Architecture register with ID, width, parent, and mutability | `Register` |
| Parent register | Backing register shared by aliases such as `x0`/`w0` | `Register::parent_id` |
| Exclusive memory tag | Byte-granular monitor state retained by CPU clear | `Aarch64Cpu::set_memory_exclusive_tag` |
| Disassembly | Decode bytes into Triton-compatible instruction and operand metadata | `Aarch64Cpu::disassemble` |
| ARM32 CPU | Concrete ARM32 register, memory, and ARM/Thumb decoder state | `port::Arm32Cpu` in `ferriton-arm32` |
| Thumb | ARM32 instruction mode; an odd PC write enables it and clear retains it | `Arm32Cpu::is_thumb`, `set_thumb` |
| IT block | Persistent sequence of Then/Else conditions applied to subsequent decoded instructions | Internal ARM32 `Cpu::it`, `it_condition` |
| APSR | ARM32 status storage backing N, Z, C, V despite separate metadata parents | ARM32 `apsr` register and `flag_shift` |
| PC relative | Aligned PC+8 (ARM) or PC+4 (Thumb), with original TBB/TBH exceptions | Native disassembly JSON `mem.pc_relative` |
| Subtracted operand | Subtraction property distinct from the immediate value or register ID | Native disassembly JSON `subtracted` |
| ARM operand properties | Shared shift, extension, VAS, vector-index and subtraction state | `ferriton_arm_operands::port::ArmOperandProperties` |
| VAS size | Original vector arrangement size in bytes, including 1Q=8 | `ArmOperandProperties::get_vas_size` |
| Extended size | Additional extension bits, including mutation retained after a failed setter | `ArmOperandProperties::get_extend_size`, `set_extended_size` |
| Shared properties core | Plain Rust target of the same verified implementation file, without the generated Python module entry point | `ferriton_arm_operands_core::ArmOperandProperties`, used by both CPU decoders |
| Plain CPU targets | Library targets compiling the verified CPU implementation files without generated Python entry points; both can link in one consumer | `ferriton_aarch64_core::{Aarch64Cpu, Register}` and `ferriton_arm32_core::{Arm32Cpu, Register}`; Register types remain distinct |
| BitsVector | Native high/low range metadata, including modifications retained after setter errors; distinct from numeric BitVector values | `ferriton_architecture_values::port::BitsVector` |
| Shared Register value | Explicit ID/name/parent/range/mutability plus ARM properties; equality/order use ID only | `ferriton_architecture_values::port::{Register, RegisterId}`; CPU wrappers remain separate |
| RegisterSource | Native CpuInterface metadata lookup boundary for the Register constructor; INVALID bypasses lookup | `ferriton_architecture_values_core::RegisterSource`, implemented by both CPU targets; direct lookup of INVALID still errors |
| Shared values core | The verified range/register/immediate implementation compiled without its verification feature, Python parser or private CPU resolver | `ferriton_architecture_values_core::{BitsVector, Register, RegisterId, Immediate, Endianness}` |
| Immediate | Native u64 immediate with independent range/properties, integer/float construction and hash-based ordering | `ferriton_architecture_values::port::{Immediate, Endianness}` |
| Symbolic variable | Metadata with explicit kind/origin/id/width, immutable generated name, mutable alias/comment; allocation belongs to the engine | `ferriton_symbolic_variable::port::SymbolicVariable`; implemented and gated, native ID ordering via `is_less_than` |
| Mode | One of 12 declared execution configuration IDs | `ferriton_modes::port::Mode`; implemented and gated |
| Modes | Independent enabled-flag set; new enables PC tracking, clear removes all flags | `ferriton_modes::port::Modes`; std-only methods, mode-dependent engine effects remain separate |
| Symbolic expression | An expression identity owning an AST, origin and taint; reference nodes point to it | `SymbolicExpression` and `ExpressionHandle` in `ferriton_ast_foundation_core`; bounded graph behavior completed under ADR-016/018 |
| AST | Mutable shared expression graph with observable evaluation, shape, hash and representation | `ferriton_ast_foundation_core` has all 55 graph kinds under ADR-025; execution engines remain separate |
| AST object identity | Allocation identity independent of node hash, evaluation or symbolic numeric ID; used for aliasing and counted weak parents | `NodeHandle` private allocation identity in the shared model; ADR-016/018 |
| Expression handle | Shared mutable expression object; handle clone differs from native metadata copy and AST duplication | `ExpressionHandle` in the shared model; ADR-016 |
| Variable tombstone | Name-to-weak-node entry whose expired node cannot be recreated while the native context retains the entry | `AstContext` weak name pool; ADR-016 |
| AST/reference foundation | Bounded six-kind graph model with real expression objects and full native MemoryAccess values | [Completed foundation](ast-foundation-unit/README.md); one shared source compiled by the plain core and verification facades |
| AST depth anchor | Context strong retention at node levels divisible by 10,000, released only by native garbage rules | `AstContext` anchors; ADR-016 retained by ADR-018 |
| Parent relation observation | Labelled membership/count of weak counted parents, excluding native address-dependent vector order | Native `ast_foundation.py` seam; raw parent-vector order remains unresolved |
| Numeric bitvector value | Declared 1..512-bit width and evaluated uint512 value, preserving native OR's unmasked output; distinct from BitsVector range metadata | `ferriton_numeric::port::BitVector`, `UnaryOp`, `BinaryOp`; numeric methods implemented and gated |
| Semantics leaf core targets | Binding-free library targets sharing the verified numeric/modes/variable port files; verification transport is feature-gated | `ferriton_numeric_core::{BitVector, UnaryOp, BinaryOp}`, `ferriton_modes_core::{Mode, Modes}`, `ferriton_symbolic_variable_core::{SymbolicVariable, VariableKind}`; ADR-014 completed |
| Path constraint value | Ordered branch flags/addresses/shared AST handles plus comment/u32 thread ID; getters select the first taken branch without evaluating it | `ferriton_ast_foundation_core::PathConstraint`; implemented on the shared graph under ADR-027 |
| Branch constraint record | Immutable taken/source/destination metadata retaining a shared mutable predicate; ownership is not an AST parent edge | `ferriton_ast_foundation_core::BranchConstraint`; read-only slice and accessors under ADR-027 |
| Path manager | Ordered constraints, path predicates/reachability and mode/expression/instruction-derived path insertion | Future integration with instruction metadata and symbolic state; not completed by the PathConstraint value-object plan |
| Instruction semantics | Execution effects including concrete/symbolic state, taint, paths, faults and access records | Planned ARM semantics and IR integration; not implemented |
| Instruction data/effects | Common metadata, physical opcode storage, operands, effect collections and shared expression ownership, independent of execution | `ferriton_ast_foundation_core::Instruction`; ADR-029 implements the approved ADR-028 plan |
| Native OperandWrapper | Explicit operand tag plus three independently retained active/inactive payloads; setters do not switch tag | `OperandWrapper` / `OperandType` in the shared core under ADR-029; distinct from the existing decoded operand enum |
| Effect-key group | Native operand-order equivalence class; members dedup by AST handle identity and retain first operand snapshot | `EffectSet<T>` orders `EffectGroup<T>` by the native first key; `members()` exposes unordered `EffectEntry<T>` values under the approved ADR-029 boundary |
| Native Instruction copy | Copies metadata and independent containers, sharing AST/expression owners; assignment preserves destination Thumb | `Instruction::clone` safely initializes native-indeterminate Thumb false; `assign_from` / `clone_from` preserve destination Thumb; explicitly set copied Thumb before equivalence comparisons |
| Instruction physical opcode | Sixteen allocated bytes, with retained tail on short replacement and separate full-u32 size metadata | `Instruction::opcode_buffer`, `set_opcode`, `size` and `set_size`; never construct an unbounded view from size |
| Scalar operator extension | Seventeen additional arithmetic, bitwise and shift AST kinds using the existing graph model, caches and ownership | Completed under ADR-018; observations in `ast_bitvector.py`, implementation in the shared graph source |
| Evaluated-value numeric boundary | A positive-width u512 AST cache may retain high bits from BVOR; reconstructing it as a constant would mask them | `ferriton_numeric_core::BitVector::from_evaluated`, implemented under ADR-018; constant construction remains distinct |
| Bitvector transform family | BSWAP/rotations/concat/extract/sign and zero extension with overload, mode, identity, mutation and printer behavior | Completed shared-model extension under ADR-020; factories exposed through `ferriton-ast-foundation-core` |
| Symbolic rotation index | AST-count rotation keeps count dependencies only when the mode expands it into signed modulo/shifts/OR; u32 overload is unaffected | `AstContext::bvrol_node` / `bvror_node` and `Mode::SymbolizeIndexRotation`, implemented under ADR-020 |
| Wrapped-positive extension | Native u32 addition of extension and operand width can wrap to a positive result at most 512 | `AstContext::sx` / `zx` preserve this domain under ADR-020; zero-result scalar execution stays excluded |
| Predicate / logical AST family | Comparisons produce logical nodes distinct from one-bit BV; Boolean factories do not apply scalar folding | `ComparisonOp`, `LogicalOp`, named `AstContext` factories; completed under ADR-022 |
| Conditional AST | Receiver modes can return an existing branch before validation; otherwise retains all edges and selected-branch symbolization | `AstContext::ite`, `NodeType::Ite`, completed under ADR-022 |
| Typed graph traversal | Iterative extraction and search across all 52 non-array kinds and expression references | `extract_nodes`, `search(root, Option<NodeType>)`, exposed through the binding-free core under ADR-022 and extended under ADR-024 |
| Copied-reference snapshot | Native shallow copies keep reference caches without registering the expression root; explicit init reconnects updates | `duplicate(node, false)` preserves the snapshot; `NodeHandle::init` reconnects it; ADR-022 supplemental native evidence |
| Statement / binding AST family | ASSERT/COMPOUND/DECLARE/FORALL/LET/STRING preserve native identity, contexts, caches, parents, copies and printers | `AstContext::{assert_, compound, declare, forall, let_, string}`; completed in the shared graph under ADR-024 |
| Native metadata string | Length-aware UTF-8 bytes including NUL, signed-char hash and raw output on the accepted Windows target; distinct from Python constructor truncation | `NodeType::String`, `NodeHandle::string_value`, `AstContext::string`; ADR-024 |
| Zero-width metadata | COMPOUND/STRING and LET bodies may have width zero; this does not broaden scalar execution widths | `NodeType::{Compound, String, Let}` and native raw caches; ADR-024 |
| Quantifier cache | FORALL is logical and always evaluates to zero; LET performs no node-level substitution and remains nonlogical | `AstContext::forall` / `let_`, `NodeType::{Forall, Let}`; solver conversion remains later work |
