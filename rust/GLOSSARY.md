# Glossary

Current module/API scope and explicit exclusions are maintained in
[R15 contracts](migration-audit-r14-r15/contracts.md). ADR references below
identify when a term was introduced; they are not a list of remaining work.

| Triton term | Meaning | Rust name |
| --- | --- | --- |
| AArch64 conditional execution paths | Integer branch/call/return/test semantics with native PC/LR, flag reads, path alternatives, taint, callbacks and partial errors | Existing Context/CallbackContext execution APIs; `execution_controlflow.rs`, ADR-114 / F2 |
| Context in-place block disassembly | Decode existing live Instructions in order; assign and advance a separate wrapping caller cursor, preserving partial writes and CPU/callback state on error | `ArmContext::disassemble_block` and scoped `CallbackContext::disassemble_block`, ADR-105; zero-cursor PC fallback changes only the current instruction label |
| BasicBlock | Ordered instruction value container: vector construction retains supplied addresses; add rebases only a new non-first instruction; erase preserves destination-slot Thumb and does not rebase survivors | `ferriton_ast_foundation_core::BasicBlock`, ADR-103; copied Thumb follows ADR-029 false, and external `instructions_mut` Vec edits use Rust move/allocation semantics |
| Concrete Context callback | Hook for a direct register or memory read or write. The active kind skips reentry and remains suppressed if a hook returns an error. | `ArmContext`, `CallbackContext`, `CallbackId` and `CallbackKind` in [the Context unit](context-callback-unit/README.md) |
| Array write synchronization | After the physical write pass, read each actual byte and use it to update the symbolic array before erasing the byte owner. | `ArmContext::write_memory` and `write_memory_area` use `SymbolicRegistry::concretize_memory_byte_from_value`. |
| TaintEngine copy versus assignment | Both copy independent sets and share source modes; native construction uses source CPU, assignment retains destination CPU, and both use the source symbolic registry | `TaintEngine::clone` / `assign_from` implemented under [ADR-051](taint-engine-copy-unit/README.md); CPU and registry remain explicit caller arguments |
| TaintEngine | Stores taint for parent registers and individual memory bytes. Memory propagation also updates the current symbolic byte expressions. | Binding-free `TaintEngine` implemented under [ADR-049](taint-engine-unit/README.md) |
| TAINT_THROUGH_POINTERS | Allows a memory query to include the base, index and segment parent-register flags. | `Mode::TaintThroughPointers`, shared by the registry and taint queries |
| Native symbolic memory area | Increasing wrapped byte operations with arbitrary length; each symbolized byte has a separate 8-bit variable and an empty alias | `SymbolicRegistry::{symbolize_memory_area, symbolic_memory_area_value, is_memory_range_symbolized}`; implemented under [ADR-047](symbolic-memory-area-unit/README.md) |
| Concretization array flag | Controls importing concrete bytes into the array separately from erasing byte owners; false preserves the current root and symbolic array values without reading CPU memory | `SymbolicRegistry::{concretize_memory_byte_with_array, concretize_memory_with_array}`; existing default methods delegate with true under [ADR-047](symbolic-memory-area-unit/README.md) |
| SymbolicEngine state copy | Independent containers/counters retaining shared expression, variable, path-AST, mode, context and current array identities | `SymbolicRegistry::clone`; implemented and verified under [ADR-045](symbolic-engine-copy-unit/README.md) |
| Retained array on engine assignment | Native `operator=` adopts source state but omits `memoryArray`, leaving the destination's current root intact | `SymbolicRegistry::assign_from`; native distinction from clone preserved under [ADR-045](symbolic-engine-copy-unit/README.md) |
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
| Parent relation observation | Weak counted-parent membership, public parent/ancestor traversal and explicit graph editing | `NodeHandle::{parents,set_parent,set_parents,remove_parent}`, `extract_parents`; R04. Different-process allocator address order remains outside the contract |
| Numeric bitvector value | Declared 1..512-bit width and evaluated uint512 value, preserving native OR's unmasked output; distinct from BitsVector range metadata | `ferriton_numeric::port::BitVector`, `UnaryOp`, `BinaryOp`; numeric methods implemented and gated |
| Semantics leaf core targets | Binding-free library targets sharing the verified numeric/modes/variable port files; verification transport is feature-gated | `ferriton_numeric_core::{BitVector, UnaryOp, BinaryOp}`, `ferriton_modes_core::{Mode, Modes}`, `ferriton_symbolic_variable_core::{SymbolicVariable, VariableKind}`; ADR-014 completed |
| Path constraint value | Ordered branch flags/addresses/shared AST handles plus comment/u32 thread ID; getters select the first taken branch without evaluating it | `ferriton_ast_foundation_core::PathConstraint`; implemented on the shared graph under ADR-027 |
| Branch constraint record | Immutable taken/source/destination metadata retaining a shared mutable predicate; ownership is not an AST parent edge | `ferriton_ast_foundation_core::BranchConstraint`; read-only slice and accessors under ADR-027 |
| Path manager | Ordered path storage, range/thread filtering, predicate folds, address reachability and three mode-sensitive push overloads | Implemented on the shared AST graph under ADR-031; see the [checkpoint](path-manager-integration/README.md) and [native contract](path-manager-plan.md) |
| Symbolic registry | Per-engine counters and weak ID tables for variables and expressions. AST nodes and returned snapshots can own the registered objects | `ferriton_ast_foundation_core::SymbolicRegistry` in [ADR-033](symbolic-registry-integration/README.md) |
| Byte-backed symbolic memory | Address-to-expression table with one owning expression per byte. A missing entry reads through concrete CPU memory in bitvector mode | `SymbolicRegistry` state implemented under [ADR-036](symbolic-memory-unit/README.md) |
| Aligned memory cache | Optional exact address/size lookup returning the current AST of an existing expression; array mode bypasses it and suppresses invalidation | `SymbolicRegistry` aligned owners; [ADR-036](symbolic-memory-unit/README.md) and [ADR-038](symbolic-array-memory-integration/README.md) |
| Memory array owner | Lazily allocated current ARRAY/STORE expression; retained reads own earlier array histories, and byte-table entries can have zero scalar width | `SymbolicRegistry::memory_array` and fixed-address memory APIs under [ADR-038](symbolic-array-memory-integration/README.md) |
| Memory expression removal | Erases the expression ID and drops byte mappings at its current origin. In array mode the array history and aligned cache stay live | `SymbolicRegistry::remove_memory_expression` under [ADR-041](symbolic-memory-removal-unit/README.md) |
| Register expression removal | Erases a registered register-expression ID and clears the parent cell at its current origin; concrete state and retained AST references survive | `SymbolicRegistry::remove_register_expression`, implemented under [ADR-043](symbolic-register-removal-unit/README.md) |
| Effective address (LEA) | Bitvector AST formed from the direct base/index/scale/displacement fields; its evaluated address changes when referenced symbolic registers change | `MemoryAccess::lea` and `SymbolicRegistry::init_lea_ast`, implemented under [ADR-039](symbolic-address-integration/README.md); decoder decorators and instruction dispatch remain separate |
| Implicit address-register read | Valid segment/base/index ASTs appended sequentially after a completed instruction load; later errors retain earlier effects | `SymbolicRegistry` and `ArmContext::memory_ast_for_instruction`, ADR-059; segment LEA arithmetic is delivered by the later segment integration |
| MemoryState | Callback-free CPU memory access boundary providing actual concrete bytes and the GPR width for array indexes; CPU addresses stay u64 | `ferriton_architecture_values_core::MemoryState`, implemented by both ARM CPU cores |
| Expression slice | An owning snapshot keyed by expression ID, containing the seed and its transitive AST reference dependencies | `SymbolicRegistry::slice_expressions` in [ADR-033](symbolic-registry-integration/README.md) |
| Instruction semantics | Execution effects including concrete/symbolic state, taint, paths, faults and access records | Public owner/scoped decoded/prepared instruction/block execution; ADR-143 covers all 175 AArch64 and 92 ARM32 native routes and finite defined forms; R01 adds accepted MOV lane/taint fixes. This is reference-handler scope, not the entire ARM ISA |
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
| Native metadata string | Arbitrary length-aware bytes including NUL and invalid UTF-8; byte storage/hash/copy/export is lossless | `MetadataString`, `AstContext::string_bytes`, node/variable/expression/path/instruction byte APIs and lifters under R10; UTF-8 convenience views have documented replacement/error behavior |
| Zero-width metadata | COMPOUND/STRING and LET bodies may have width zero; this does not broaden scalar execution widths | `NodeType::{Compound, String, Let}` and native raw caches; ADR-024 |
| Quantifier cache | FORALL is logical and always evaluates to zero; LET performs no node-level substitution and remains nonlogical | `AstContext::forall` / `let_`, `NodeType::{Forall, Let}`; enabled solver converters retain their separately validated sort/quantifier domain |
| Context LEA force quirk | Context omits its accepted force argument, using the engine's true default; explicit engine false alone preserves nonzero addresses | `ArmContext::{init_lea_ast, init_lea_ast_engine}` and `SymbolicRegistry::init_lea_ast_with_force`, implemented under ADR-055; [native plan](context-lea-plan.md) |
| Post-read-hook LEA refresh | After each successful concrete memory-read hook, an existing LEA and concrete address are rebuilt before the next hook or physical read; refresh errors keep active suppression | `ArmContext::read_memory_with_lea` and the scoped callback view, implemented under ADR-055 |
| Sequential address operand materialization | Read and construct the base node before invoking the index's concrete callback, preserving earlier constants and retained symbolic owners | `SymbolicRegistry::{init_lea_ast_with_reader, register_ast_from_value}`, implemented under ADR-055; [research](research/context-lea-contracts.md) |
| Decorated operand AST | Apply extension, shift or vector extraction to a completed register source, in that precedence order; immediates use shift only | `SymbolicRegistry::{decorate_register_ast_with_reader, immediate_ast_with_reader}` and `ArmContext::{register_ast, immediate_ast}`, ADR-057 |
| Extra operand register read | Resolve and construct a count/carry AST after the source projection, allowing callbacks to change physical or symbolic ownership without borrowing the registry across reentry | Shared reader closures; counts use their low eight bits, RRX reads pinned ARM32_C, and ROR uses the existing mode-sensitive factory, ADR-057 |
| Already-read memory projection | Combine pre-callback byte/aligned owners with refreshed concrete bytes, while array selection follows the current LEA | `SymbolicRegistry::memory_ast_from_value` and mutable Context memory/wrapper AST paths, ADR-059 |
| Instruction input publication | Append a completed decorated node with original operand metadata and exact shared ownership; count/carry reads do not independently become inputs | Existing `EffectSet` through `*_ast_for_instruction`, ADR-059; no effect rollback on a later read failure |
| Shared instruction target | Standard shared mutable instruction storage permitting callback inspection and nested creation, with fallible publication borrows | `ferriton_arm_context_core::InstructionHandle`, `Rc<RefCell<Instruction>>`, ADR-061 |
| Live-ID instruction attachment | Append still-registered live IDs allocated since the pre-callback boundary in ascending order; stamp late metadata and return the actual vector tail | `SymbolicRegistry::attach_instruction_expressions`, ADR-061; exact owners and duplicate vector slots are retained |
| Raw assignment synchronization | Install the canonical parent owner before callbacks, evaluate once, write the captured physical value without concretizing, then publish effects | `ArmContext::create_register_expression`, ADR-061; callback owner mutations and partial failures survive |
| Native custom-register insertion | Classify flags by CPU ID, resolve canonical parent metadata, use fixed byte/word placement and zero-extend large assignments from input width | `SymbolicRegistry::insert_register_ast_with_reader`, ADR-061; symbolization keeps its preservation branch |
| Instruction volatile expression | Allocate an existing non-null root and attach all live auxiliary IDs without requiring scalar width | `create_volatile_expression` on registry, Context and scoped callback view, ADR-061; zero-width metadata/array/compound roots remain accepted |
| Instruction memory creation | Install descending byte/array owners, publish implicit reads and exact store, perform a captured raw write, then allocate the original-store expression and attach live IDs | `create_memory_expression` on registry, Context and scoped callback view, ADR-063 |
| Operand-aware physical memory write | Validate against independent public bit width, then write the low byte-sized physical range without concretization | `MemoryState::write_concrete_memory_operand` and both ARM implementations, ADR-063 |
| Creation attachment boundary | Exclude aligned-cache owners and their auxiliaries, include a fresh lazy ARRAY and callback-created live expressions | `SymbolicRegistry::{prepare_memory_expression, finish_memory_expression}`, ADR-063 |
| Direct solver-free AST simplification | Apply ordered AST-returning callbacks with a FIFO worklist, visiting shared nodes once per edge occurrence and preserving partial mutation on errors | `simplify_ast_with`, `SymbolicRegistry::simplify` and Context `simplify`, ADR-065; later callback-aware expression allocation is integrated under ADR-067 and its instruction consumers |
| Root-only AST callback dispatch | Pass an optional owner through one callback chain without walking children; wrong-kind validation depends on whether any callback exists | `ArmContext::process_ast_callbacks` and the scoped callback view, ADR-065 |
| Unsuppressed symbolic callback chain | Each callback receives the prior returned owner; symbolic nesting and calls after errors run without concrete-kind suppression | `CallbackKind::SymbolicSimplification` and `on_symbolic_simplification`, ADR-065 |
| Direct callback-aware memory symbolization | Publish one variable, synchronize one captured raw value, then allocate aligned/array/descending byte owners with callbacks | `ArmContext::symbolize_memory` and scoped `CallbackContext::symbolize_memory`, ADR-073 |
| Mutable memory-read registration | Safely mutate the live operand before the ordinary LEA refresh while sharing order and suppression with immutable hooks | `ArmContext::on_memory_read_mut`, ADR-073; existing immutable registration is retained |
| Aligned symbolization snapshot | Cache keys use the pre-GET address/size while expression origin copies the live post-GET operand | `SymbolicRegistry::install_aligned_memory`, ADR-073 |
| Callback-supplied array index width | Numeric STORE uses the current array sort, initially GPR width; later GPR-indexed reads can fail if callbacks change it | Existing `AstContext::store` reused by direct symbolization, ADR-073 |
| Callback-aware memory-area symbolization | Check the engine, then symbolize ascending fresh bytes with empty aliases, releasing each result before the next iteration and retaining prefix effects on failure | `ArmContext::symbolize_memory_area` and scoped `CallbackContext::symbolize_memory_area`, ADR-075 |
| Memory block through control flow | Fetch and decode consecutive concrete starts, including the first control-flow instruction, preserving original cursor advancement and returning a block without rebasing labels | `ArmContext::disassemble_until_control_flow` and scoped `CallbackContext::disassemble_until_control_flow`, ADR-107; pending IT and Context mutations survive stops/errors, returned copies follow ADR-029 false Thumb |
| Mutable-filter memory block | Append decoded copy, advance original cursor, then invoke a live-vector filter; true stops, final block copies again | `ArmContext::disassemble_with_filter` and scoped `CallbackContext::disassemble_with_filter`, ADR-109; nullable precedence, both clone(false) boundaries and retained Context/IT/suppression rules |
| Bounded NOP execution | Live decode or prepared semantics with real symbolic PC assignment, physical writes, PC untaint and common IR lifecycle | Owner `ArmContext::{process_nop, build_nop_semantics}` with `InstructionHandle`, ADR-111; non-NOP types use the approved migration-unit error |
| NOP fault | Native no-fault or explicit invalid-type undefined-instruction result; both complete post-IR | `NopFault::{NoFault, UndefinedInstruction}` with values 0/3; this is not general ISA dispatch |
| Common IR cleanup | Sticky instruction taint followed by symbolized-first filtering, registry expression removal/concretization and AST garbage collection | NOP/invalid-type lifecycle under ADR-111; effect nodes and expression roots are filtered independently |
| Effect node retention | Filter existing members by optional AST node, removing empty first-key groups without copying retained entries | `EffectSet::retain_nodes`, ADR-111; preserves group order, node identity and shared ownership |
| Conditional ARM destination | Native ITE retains the old value and publishes effects even for a false condition | Shared live ARM32 conditional destination and taint helpers, ADR-115 |
| Instruction set selection bit | Target bit zero selects Thumb for register exchange; immediate exchange toggles mode | ARM32 PC clearing and delayed `set_thumb`, ADR-115 |
| Raw-PC link | BL computes LR from the physical PC plus size, OR current Thumb, before publishing PC | ARM32 BL/BLX shared factories, ADR-115 |
| Thumb IT execution | Decoder retains condition schedule and suppresses eligible narrow flag writes; handler only advances PC | Existing decoder plus shared execution PC tail, ADR-115 |
| Native scalar bit transform | Logical, shift, rotation, scan and permutation ASTs with ordered live expression publication | AArch64 `execution_bitops.rs`, ADR-116 |

## AArch64 arithmetic programs (ADR-117)

F4b groups carry arithmetic, scalar multiply/accumulate/long/high products and signed/unsigned division through the shared execution APIs. Native carry reads are instruction effects; division retains its zero-divisor ITE. Long extensions add 32 bits, high products add 64 and extract 127:64.

## AArch64 conditional selection (ADR-118)

F4c groups CSEL/CSINC/CSINV/CSNEG and CINC/CINV/CNEG/CSET/CSETM aliases. Selection uses native condition ASTs without creating paths; alias-specific taint policies are preserved in `execution_select.rs`.

## AArch64 conditional comparison (ADR-119)

F4d groups CCMP/CCMN register and immediate forms. A volatile temporary precedes the incoming-condition snapshot; four flag ITEs choose computed flags or NZCV fallback bits. Source-only temporary taint and C/N/V/Z publication live in `execution_comparison.rs`.

## ARM32/Thumb integer programs (ADR-120)

F4e groups scalar logical/tests, carry/reverse arithmetic, additional shifts/CLZ, multiply/long accumulate and division under existing live execution APIs. Native conditional flags, paired publication and taint quirks are implemented in the ARM32 execution modules.

## Field parsing and packing (F4f, ADR-121)

Native scalar bitfields keep their extract/concat/extension ASTs through `execution_fields`
and `execution_arm32_fields`; public callers retain the existing processing and prepared
semantics APIs. Paired extend/add means two independent halfword operations in one
ARM32 scalar register, with no cross-lane carry. Taint follows native handlers rather
than projecting expression dependencies onto retained bits.

- **AArch64 memory programs**: F4g's 64 native non-structure transfer handlers,
  shared live writeback and reused per-byte exclusive monitor. Native reservation
  success requires any tagged byte in the access; ordinary stores retain tags.
- **AArch64-first delivery**: finish AArch64 capability groups before additional
  ARM32/Thumb coverage; W-register forms remain AArch64. ADR-122.

- **AArch64 system/control capability**: F4h's 21 native address, system, barrier, fault and authenticated control handlers.
- **AArch64 fault latch**: ISA-owned exception state reset after pre-IR; callback reentry may replace the outer returned fault.
- **Native pointer authentication model**: signing preserves pointer identity, branches use the unmodified target and ignore modifiers.

- **Native SIMD capability**: F4i's eight dedicated AArch64 handlers and shared vector forms, preserving the pinned library's packed rather than hardware per-lane behavior.
- **Structure-load expression taint**: native LD3/LD4/replicate handlers mark the resulting expressions without changing register-taint engine state.
- **Dispatch-ID coverage**: static routing evidence for the native handler table; distinct from decoded-form behavioral conformance.

- **ARM32 packet memory capability (F4j):** Native narrow, paired and word-exclusive memory programs through the six existing public execution routes; preserves symbolic/taint, conditional publication, writeback and callback effects. Hardware atomicity is outside this contract.

- **ARM32 completion capability (ADR-126)**: stack/multi-register transfers, table dispatch and packed DSP through `execution_arm32_completion`; UMAAL shares the existing paired-multiply engine.
- **Native instruction routing coverage**: a Rust route for each handler in the pinned native switch; distinct from all-encoding, arbitrary-prepared-operand or hardware conformance.

## Symbolic program export additions (ADR-127)

| Native term | Meaning | Rust API |
| --- | --- | --- |
| `liftToPython` | Complete SSA slice as Python text with helper and input declarations. | `lift_to_python` in the AST core, `ArmContext` and `CallbackContext`. |
| `liftToSMT` | Complete SMT-LIB slice, optionally asserting direct LAND conjuncts; formatting does not invoke a solver. | `lift_to_smt` in the same cores and callers. |
| `icomment` | Append instruction disassembly; existing expression comments always remain. | `instruction_comments` argument. |
## Block simplification capability

- **Dead-store elimination**: native solver-free retention of instructions from
  final register/memory expression slices and memory-access dependencies;
  `ArmContext::simplify_block` / `CallbackContext::simplify_block`.
- **Concrete snapshot**: physical register bytes, sparse memory and exclusive
  tags copied into a fresh CPU; `concrete_snapshot`. ARM32 Thumb/IT decoder
  state is deliberately fresh, matching native assignment.
- **Concrete callback donor**: the original Context whose callbacks and
  suppression remain active while a temporary CPU executes its own snapshot;
  private `concrete_callback_owner` routing.
- **Raw NOP padding**: undecoded architecture/mode NOP values inserted before
  retained instructions, using native BasicBlock rebasing and no trailing fill.

- **Concolic input replay**: `ArmContext::set_concrete_variable_value` changes a
  retained symbolic input and its original physical location. Value/path APIs
  reevaluate retained graphs; recorded taken metadata and physical output stay
  tied to the earlier execution until the caller executes or writes again.

## Context taint capability (ADR-130)

- **Taint membership**: parent-register and wrapping byte-address sets exposed
  by `tainted_registers` and `tainted_memory`; independent of physical values.
- **Expression taint**: a live expression's own flag, enumerated by
  `tainted_symbolic_expressions`; direct membership setters do not synchronize it.
- **Pointer taint query**: `is_memory_tainted` includes base/index/segment parent
  taint when configured; `is_memory_range_tainted` checks raw bytes only.
- **Manual propagation**: `taint_assignment` and `taint_union` edit the live
  execution owner and retain native overlap, width and returned-flag behavior.

## Context symbolic assignment (ADR-131)

- **Manual assignment**: `assign_register_expression` and `assign_memory_expression`
  inject a retained AST expression without creating instruction metadata.
- **Branch-selected array publication**: the memory assignment branch captured
  before callbacks determines the byte's array-root update, even if modes change.
- **Symbolic byte membership**: `is_memory_symbolized` and
  `is_memory_range_symbolized` inspect byte-owner ASTs without concrete reads.
- **Live assignment root**: later extracts and final memory SET read the source
  expression's current AST after earlier allocation callbacks may replace it.

## Concrete-state transplant (ADR-132)

- **Concrete transplant**: `set_concrete_state` copies CPU storage/tags then clears
  target symbolic bindings, retaining target analysis and decoder state.
- **Captured callback object**: the source CPU's concrete callback owner at copy
  time; later copies into that Context do not redirect earlier destinations.
- **Sparse physical memory**: `concrete_memory` includes defined zero-valued bytes
  and excludes missing bytes; iteration order is independent of native hash order.
- **Retired register-read CPU**: a physical snapshot retained if callbacks replace
  the CPU of an active register read; a safe Rust lifetime boundary.

## Runtime architecture inspection (ADR-133)

- **Register count**: native global register-ID bound, not selected inventory size.
- **Canonical parent**: parent resolved from CPU metadata for an ID; a supplied
  Register value instead resolves the parent ID stored in that value.
- **Raw NOP**: a fresh Instruction containing architecture/Thumb-selected bytes
  and default metadata; it does not consume decoder state before processing.
- **Owned inventory**: ID-sorted Register snapshots, independent of CPU lifetime,
  preserving membership without promising native pointer-set iteration order.

## Reusable analysis sessions (ADR-134)

- **Detached CPU**: a selected, physically intact ARM CPU after analysis engines
  are removed; metadata, reads and disassembly remain available.
- **Engine removal**: destruction of active analysis state and replacement of AST
  context, retaining CPU, modes, callbacks and decoder state.
- **Direct initialization**: fresh engines over the same CPU and AST context,
  restarting IDs while retaining displaced graph owners and native collisions.
- **Session reset**: engine removal/recreation followed by physical-state,
  callback and mode clearing; an unconfigured owner remains unchanged.

## Sparse memory images (ADR-135)

- **Defined range**: every physical byte has sparse-map membership, including zero
  values; an empty range is defined after the architecture guard.
- **Physical invalidation**: `clear_memory_area` erases an address/length range,
  preserving symbolic bindings, taint, exclusive tags and concrete callbacks.
- **Image reload**: area publication followed by symbolic concretization, with
  native partial writes retained on callback or missing-engine errors.

## Explicit concrete callbacks (ADR-136)

- **Explicit GET event**: `process_memory_callbacks` or `process_register_callbacks`
  dispatches the corresponding local callbacks without performing a physical read.
- **Lazy input**: externally sourced concrete state installed by a GET callback
  before an ARM consumer executes.
- **Local callback owner**: the Context whose callback container receives an explicit
  event, independently of the callback owner captured by a copied CPU.
