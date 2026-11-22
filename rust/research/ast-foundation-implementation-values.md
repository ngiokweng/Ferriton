# AST foundation implementation findings: values and formatting

Source-derived implementation notes for ADR-015, based on the pinned sibling
`../Triton` at `0ff0315021c416995e169334b25eb84f818caaeb`. This note records
research, not Rust implementation or behavioral verification. The bounded API
and exclusions remain as stated in [ast-foundation-plan.md](../ast-foundation-plan.md).

## Shared Rust core APIs

Use these existing binding-free packages directly; their library target compiles
the existing unit `port.rs` rather than copying implementations:

| Cargo package | Source/API useful here | Constraints |
| --- | --- | --- |
| `ferriton-numeric-core` | `num_bigint::{BigInt, BigUint}`; `BitVector::new(BigUint,u32)`, `value()`, `width()`, `signed_value()`, `unary(UnaryOp)`, `binary(BinaryOp,&Self)` in `../numeric-unit/src/port.rs:1,69-...` | This value masks at declared width. Triton AST nodes cache payload/evaluation independently, so do not substitute it for every node's 512-bit cached fields. Dependency closure is `num-bigint`, `num-traits`; its dev-dependencies are not consumer dependencies. |
| `ferriton-modes-core` | `Modes::new/default`, `is_mode_enabled(Mode)`, `set_mode(Mode,bool)`, `clear_modes()` in `../modes-unit/src/port.rs:49-...`; `Mode::{AstOptimizations,ConstantFolding}` | Default includes `PcTrackingSymbolic`; mode flags are shared value state. Context copies/assignment and mode-dependent constructors have distinct native semantics. |
| `ferriton-symbolic-variable-core` | `SymbolicVariable::new(VariableKind,u64,usize,u32,String)`, `get_type/origin/id/size/name/alias/comment`, `set_alias/set_comment` in `../symbolic-variable-unit/src/port.rs:16-...` | Native AST Context interns by variable name and owns a separate concrete value. The shared metadata object is not the pool. A variable node retains the metadata handle and reads its current fields. |
| `ferriton-architecture-values-core` | `BitsVector::{new,default,get_high,get_low,get_vector_size,get_max_value,set_high,set_low,set_bits}`; `Register::{default,new,get_id,get_parent,get_bit_size,get_size,get_name,get_type,is_mutable,properties,properties_mut}`; `Immediate::{default,new,from_float,set_value,get_value,get_bit_size,get_size,get_type,properties,properties_mut}` in `../architecture-values-unit/src/port.rs` | `Register` and `Immediate` derive `Clone`, but equality follows native IDs/value rules, not every stored property. Use clone for native value copies. Constructors give meaningful argument errors. Avoid constructing non-ARM real registers from a CPU; memory origin inputs should use the characterized Register values. This package depends on `ferriton-arm-operands-core`, itself plain Rust. |

The new graph crate can depend on these four packages, `num-bigint` if needed
for the source's 512-bit hash intermediates, and std. Do not import a unit crate:
that would bring its PyO3 verification package into the production dependency
closure. Match the existing core manifests' `path = "../<unit>/src/port.rs"`,
`test = false`, `doctest = false` pattern for a binding-free target. Keep adapter,
serde/PyO3 transport, and native Triton oracle code behind the unit's verification
feature. The foundation crate shares graph, expression and memory modules in one
package because the native values point to each other.

## MemoryAccess native value contract

Source: `src/libtriton/arch/memoryAccess.cpp:17-39,45-48,51-126,131-168,173-190,195-...`
and `includes/triton/memoryAccess.hpp:40-...` in the pinned checkout.

* Default state is address `0`, PC-relative `0`, null LEA, default BitsVector,
  and default segment/base/index Registers and scale/displacement Immediates.
  The sized constructor writes the address before validating size: zero raises
  `MemoryAccess::MemoryAccess(): size cannot be zero.`; otherwise only byte
  sizes `1,2,4,8,10,16,32,64` pass, with other sizes raising
  `MemoryAccess::MemoryAccess(): size must be aligned.`. A failed construction
  has no object to inspect; do not invent a partially returned value.
* Store `size` through range `(size*8 - 1, 0)`. `getBitSize()` is range width;
  `getSize()` is integer division by 8. Range mutation inherited from
  `BitsVector` may decouple bounds from byte size; equality and overlap use
  `getSize`, while formatting exposes bit-size and high/low.
* The five nested value getters in the mutable API return references:
  segment/base/index `Register`, displacement/scale `Immediate`. Their setters
  assign full values, including range and ARM operand properties. Rust getters
  need explicit mutable access methods or field mutation through a borrowing
  closure if the public API needs native-style mutation. Copy/assignment value-
  copy all five nested values, address, PC-relative and BitsVector bounds.
* LEA is an optional shared AST handle. `setLeaAst` simply aliases it; copying
  MemoryAccess aliases LEA while copying the other fields. Equality ignores LEA.
  This value edge participates in graph lifetime and must use the same shared
  node identity as ordinary AST and expression roots.
* `isOverlapWith` compares half-open byte ranges with native wrapping `u64`
  addition: `a <= b && b < a+size` or vice versa. At address overflow this is
  intentionally not mathematical interval overlap.
* Equality checks address, byte size, base/index/scale/displacement/segment,
  and PC-relative value. Nested equality is native Register ID equality and
  Immediate native equality, so properties are not independently compared.
  `<` computes a wrapping `u64` hash-combine of only address then byte size;
  distinct values can compare equivalent and equal values can have different
  metadata. Do not derive Rust `Ord` from equality or from all fields.
* Stream format is `[@0x<lowercase-hex-address>]:<decimal-bits> bv[<high>..<low>]`.
  It does not print the addressing registers, displacement, scale, PC-relative
  value, or LEA.

The SymbolicExpression origin uses this actual MemoryAccess object by value; a
pair of address and size is not an equivalent origin.

## SymbolicExpression copy, root update and formatting

Source: `src/libtriton/engines/symbolic/symbolicExpression.cpp:26-289`,
`includes/triton/symbolicExpression.hpp:...`.

* Native construction accepts an absent AST. Defaults include address
  `u64::MAX`, untainted, default origin values, and caller-supplied ID/type/
  comment. `getAst`, `getNewAst`, formatted ID/comment/expression each have
  distinct no-AST errors; `isSymbolized()` instead returns false. Keep the
  optional root state and exact operation-specific error strings.
* Copy construction and `operator=` share the AST handle; copy ID, comment,
  taint, origin values, type, and address. Neither copies disassembly: a newly
  copy-constructed object's disassembly is default-empty, while assignment
  retains the destination's existing disassembly. Keep handle clone, object
  copy/assignment, and graph `newInstance` separate operations.
* `setAst` first no-ops on identical handle. For a different non-null root it
  adds the old root's live parent handles to the new root, assigns the new root,
  then calls `initParents()` only if there was no old root or old/new root
  properties fail `canReplaceNodeWithoutUpdate`. Thus suppressing re-init may
  intentionally leave reference-node cached values stale. Native setter
  dereferences the new pointer while linking/reinitializing; null setter calls
  are outside the safe characterized domain.
* ID formatting consults the root's *context*. SMT is `ref!<id>`; Python is
  `ref_<id>`. Pcode memory is `@[0x<lowercase-hex-address>:<decimal-bit-size>]`,
  register is `<native-register-name>_<id>`, and other expression types are
  `tmp_<id>`. Pcode memory uses full origin memory; Pcode register uses
  `Register::getName()`, whose name can incorporate VAS properties.
* Formatted comments are empty for empty comment; otherwise SMT/Pcode prepend
  `; ` and Python prepends `# `. Invalid representation errors arise from
  expression formatting only if its context can hold that invalid mode; normal
  `AstRepresentation::setMode` rejects it.
* SMT expression formatting defines a bitvector with AST width, but uses the
  array-definition path for array roots (which is outside this node boundary).
  Python/Pcode emit `<formatted-id> = <root>`. A non-empty comment is appended
  as one space plus the formatted comment. Preserve UTF-8 strings, embedded NUL,
  and newlines end-to-end; do not trim or escape comment metadata.

Expression type/origin/address/comment/disassembly setters mutate independent
fields. `setOriginMemory` or `setOriginRegister` does not change type. The
ReferenceNode retains the real shared expression handle; expression copies
must not silently become fresh reference identities.

## AST printer/evaluation source traps

Native AST query caches live on `AbstractNode`: type, width, mask, signedness,
symbolization/logical/array flags, evaluation, hash and level are returned as
cached state (`ast/ast.cpp:62-176`). Erroring `init()` paths can leave new child
slots installed and these old caches intact. Keep fields explicit and update
them only at the same successful point as native initialization.

* `INTEGER` has width 0, evaluation 0, level 1; payload from `getInteger()` is
  separate. Hash is a source-specific 512-bit recurrence; it is not numeric
  payload equality and must use modular fixed-width arithmetic (`ast.cpp:2654-
  2684`, `:3483-3505`).
* `BV` has two actual INTEGER children (payload and size); constructor masks
  payload, then `init()` reads child payloads, narrows size to `u32`, rejects
  too few children, wrong child type, zero size and >512 in source order. It
  installs both slots before `init` validates, so failed reinit's child/cache
  state is observable (`ast.cpp:2161-2208`).
* `BVADD`/`BVXOR` require at least two children; check count, width mismatch,
  then array status. Evaluation uses only the first two while hash, symbolized
  aggregation, depth and parent registration process every child. Extra native
  child slots therefore matter, even though printers show operands `[0]` and
  `[1]` only (`ast.cpp:484-...`, `:2107-...`).
* All three representations are distinct source code, not one canonical form
  with a token substitution. For example BVADD SMT is `(bvadd a b)`, Python is
  `((a + b) & 0x<mask>)`, and Pcode is `(a + b)`; inspect the per-type printer
  overloads in `ast/representations/ast*SmtRepresentation.cpp`,
  `ast*PythonRepresentation.cpp`, `ast*PcodeRepresentation.cpp`. Existing
  outputs are exact strings; streaming uses hex for Integer and context-specific
  names for variables and references. Prefer deriving emitted syntax directly
  from these overloads and table-testing corpus examples for each representation.
* A REFERENCE prints its current expression formatting/ref ID and dereference
  follows the expression's current root. The expression's context controls
  printer selection, even when the caller's AstContext created the reference.
  `reference()` may return an existing operand under AST optimizations before
  a new ReferenceNode is made; constant folding then behaves separately.
* The native solver-backed AST evaluation branches are not proof of support: the
  pinned oracle disables Z3/Bitwuzla. The bounded INTEGER/BV/VARIABLE/BVADD/
  BVXOR paths are concrete and should port exact source operations; don't pull
  in a solver crate or claim evaluation of unsupported symbolic constructs.
* Printers index the required child positions directly, so malformed too-short
  child vectors can crash/UB rather than yield a reliable native error. Keep the
  plan's exclusion for formatting those malformed states; snapshots and init
  errors remain in scope.

## Implementation checklist for this boundary

1. In the coupled crate, import the existing core APIs listed above, not their
   verification units; compile a minimal consumer to confirm public APIs and
   dependency closure before wiring the binding-enabled adapter.
2. Define MemoryAccess around existing cloned metadata types and one optional
   shared AST edge; encode source size/address semantics and separate equality,
   ordering and overlap tests.
3. Define SymbolicExpression with `Option<SharedNode>`, shared MemoryAccess/Reg
   origins by value, and explicit `clone_handle`, `copy_construct`, and
   `copy_assign_from` methods. Test missing-root errors, source-update
   suppression/staleness, and disassembly behavior.
4. Keep cached node output distinct from recomputation. Port operator-specific
   formulas and all three printers from source; validate exact strings and
   512-bit values on recorded inputs before expanding into more graph behavior.
5. Add deep traversal/formatting tests with bounded stack. The native suite
   overflows 256 KiB at 10,001-depth cases, but the Rust implementation should
   complete safely; use explicit work stacks or an iterative writer so dropping
   deep owned graphs cannot recurse at release either.
