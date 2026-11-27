# R07-R10 compatibility contracts

This document separates measured differences from native undefined behavior and
unverified combinations. Exact fixture results do not imply universal allocator,
destructor or arbitrary reentry equivalence.

## R07/R08 callback and engine ownership

The [lifetime checkpoint](../lifetime-audit-unit/CHECKPOINT.md),
[native probes](../lifetime-audit-fixtures/native-probes.json) and
[typed tests](../arm-context-core/tests/lifetime_audit.rs) establish these defined
cases for ARM32 and AArch64:

- Clearing/erasing an active registration followed by a throw, or symbolic null
  return, preserves the exact failure and partial state. Concrete suppression
  remains sticky; symbolic dispatch remains unsuppressed. The exceptional exit
  avoids incrementing an invalidated list iterator
  ([native dispatch](../oracle-native/triton-pinned/src/libtriton/callbacks/callbacks.cpp:193)).
- Populated cross-architecture symbolic assignment keeps the destination's old
  `memoryArray`, because native assignment omits that member
  ([native assignment](../oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicEngine.cpp:75)).
  A subsequent read fails with `SelectNode::init(): Size of indexing must be equal.`;
  later byte assignment replaces the array and updates the copied source CPU,
  preserving the old destination CPU. Both directions and eight seeds match.
- Explicit `Context::processCallbacks` may remove/recreate engines when no engine
  method is suspended. Its retained root evaluates to 7 and its next expression
  receives ID 0 in both implementations.

The following are **observed ownership differences**, not native UB exclusions:

| Operation | Native behavior | Supported Rust behavior |
| --- | --- | --- |
| Clear/erase the active callable | Captured sentinel is destroyed inside the callback. | The active `Rc` retains captures until return/unwind; then releases them. |
| Repeated live `initEngines` | Raw engine pointers are overwritten without deletion; a weak variable remains alive even after Context destruction. | Retired engines stay alive until Context drop, then release. |
| Copy concrete state | CPU callback provenance uses a nonowning pointer to the donor. | The destination retains the donor `Rc`; donor callback borrow conflict returns `Concrete callback owner is already borrowed.` before callback or physical mutation. Retry succeeds after releasing the borrow. |

Relevant implementations are native
[clear](../oracle-native/triton-pinned/src/libtriton/callbacks/callbacks.cpp:91),
[init](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:539),
[destruction](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:187),
[concrete-state copy](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:449),
and Rust [callback traversal](../arm-context-core/src/lib.rs:148),
[retired engines](../arm-context-core/src/engine_lifecycle.rs:18),
[donor retention](../arm-context-core/src/concrete_state.rs:10).

Native UB is excluded narrowly. Ordinary return after erasing the active list
iterator reaches an invalid iterator increment; Rust's previously approved
safe extension stops traversal. Deleting an engine while one of its methods is
suspended is excluded only where subsequent source accesses use the deleted
`this`: `newSymbolicExpression` writes
[`this->symbolicExpressions`](../oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicEngine.cpp:423)
after simplification, and compound
[simplification](../oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicSimplification.cpp:205)
can access `this->callbacks` again for children. Explicit dispatch above is not
part of that exclusion. Arbitrary destructor reentry and alias combinations
remain unverified rather than being declared UB as a group.

## R09 value containers and local addresses

Native [Instruction::copy](../oracle-native/triton-pinned/src/libtriton/arch/instruction.cpp:74)
omits Thumb. Assignment into an initialized destination therefore preserves its
Thumb flag. Fresh native copy construction leaves that field uninitialized;
reading it is outside the defined comparison, while Rust initializes it false.
Native [BasicBlock](../oracle-native/triton-pinned/src/libtriton/arch/basicBlock.cpp:20)
stores a vector and exposes its mutable storage.

Rust's named block methods preserve defined destination-slot behavior:
[replace](../ast-foundation-unit/src/port.rs:4313),
[insert](../ast-foundation-unit/src/port.rs:4323),
[erase range](../ast-foundation-unit/src/port.rs:4344), and
[resize](../ast-foundation-unit/src/port.rs:4362). The
[raw Vec accessor](../ast-foundation-unit/src/port.rs:4373) explicitly uses Rust
move/allocation semantics. Arbitrary external vector edits and capacity-driven
C++ relocation do not acquire a parity promise from the named methods.

Native [effect sets](../oracle-native/triton-pinned/src/libtriton/includes/triton/instruction.hpp:78)
order pairs by operand then shared AST address. Rust
[`entries_by_address`](../ast-foundation-unit/src/port.rs:3818) exposes that
comparator using its own live local addresses, including null before owners.
Separate processes cannot promise the same labelled sequence from independent
allocators. Membership and the ordering rule are verified; foreign pointer
identity and allocation sequence are not. See the
[value-container checkpoint](../value-container-unit/CHECKPOINT.md).

## R10 exact bytes and text views

[`MetadataString`](../symbolic-variable-unit/src/metadata.rs:15) retains exact
bytes plus a cached replacement-character text view. Existing borrowed text
getters and Display expose that lossy view for invalid UTF-8; they do not change
the stored bytes. Checked UTF-8 access and fallible text printers/lifters reject
invalid bytes with `Metadata is not valid UTF-8; use the bytes API: ...`
([decoder](../ast-foundation-unit/src/port.rs:5048)). This is an explicit Rust
text-interface boundary; native `std::string` remains length-aware byte data.

Exact byte constructors/getters/setters cover STRING, LET, variable aliases and
comments, expression comments/disassembly, paths and instruction/block streams.
Representative public entrypoints are
[STRING getter](../ast-foundation-unit/src/port.rs:479),
[STRING construction](../ast-foundation-unit/src/port.rs:6091),
[LET](../ast-foundation-unit/src/port.rs:6228),
[variable construction](../symbolic-variable-unit/src/port.rs:63),
[AST printing](../ast-foundation-unit/src/port.rs:5065),
[Python/SMT lifting](../ast-foundation-unit/src/port.rs:4866),
[Context lifters](../arm-context-core/src/dot.rs:7), and
[Z3 byte-symbol inventory](../solver-core/src/z3_backend.rs:310).
Copy/assignment, signed-byte string hashing and instruction expression stamping
retain original bytes. LET keys in both solver converters also use exact bytes.

High-level byte APIs now enter the same staged operations as UTF-8 callers.
The String APIs delegate to their byte counterparts before metadata is published:

| Operation | Owner API | Scoped callback API |
| --- | --- | --- |
| New expression, including extension auxiliaries | [new_expression_bytes](../arm-context-core/src/lib.rs:737) | [new_expression_bytes](../arm-context-core/src/lib.rs:2195) |
| Volatile/register/memory expression | [volatile](../arm-context-core/src/lib.rs:1058), [register](../arm-context-core/src/lib.rs:1111), [memory](../arm-context-core/src/lib.rs:1198) | [volatile](../arm-context-core/src/lib.rs:2214), [register](../arm-context-core/src/lib.rs:2236), [memory](../arm-context-core/src/lib.rs:2259) |
| Operand expression dispatch | [create_expression_bytes](../arm-context-core/src/lib.rs:1339) | [create_expression_bytes](../arm-context-core/src/lib.rs:2282) |
| Memory/register symbolization | [memory](../arm-context-core/src/lib.rs:1695), [register](../arm-context-core/src/lib.rs:1799) | [memory](../arm-context-core/src/lib.rs:2143), [register](../arm-context-core/src/lib.rs:2382) |
| Free input and exact alias lookup | [allocation](../arm-context-core/src/concolic.rs:27), [lookup](../arm-context-core/src/concolic.rs:58) | [allocation](../arm-context-core/src/concolic.rs:353), [lookup](../arm-context-core/src/concolic.rs:362) |
| Expression symbolization/path push | [symbolize](../arm-context-core/src/concolic.rs:211), [path](../arm-context-core/src/concolic.rs:295) | [symbolize](../arm-context-core/src/concolic.rs:459), [path](../arm-context-core/src/concolic.rs:512) |

Callback-free registry counterparts cover the same alias/comment operations,
including staged [memory](../ast-foundation-unit/src/port.rs:2144) and
[register](../ast-foundation-unit/src/port.rs:2858) variable creation. Context also
has explicit callback-free byte allocation/symbolization APIs. No remaining
String-only alias/comment convenience endpoint is being substituted by a
post-return setter to claim callback parity.

This distinction matters because native aliases are installed before subsequent
raw writes/simplification
([memory](../oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicEngine.cpp:583),
[register](../oracle-native/triton-pinned/src/libtriton/engines/symbolic/symbolicEngine.cpp:632)).
Memory comments likewise enter aligned, descending-byte and final-expression
owners before later callbacks. The new APIs preserve those stages and byte
prefixes; a setter applied after return would be too late.

The [typed tests](../arm-context-core/tests/metadata_bytes.rs) cover callback
snapshots, scoped calls, origin/kind preservation, path metadata, instruction
attachment, missing-engine guard priority and consumed IDs on callback failure.
Native families 6-9 add nested auxiliary comments, register alias, memory comment
and memory alias snapshots. The staged supplement preflight matches all
[2,465 requests](../metadata-bytes-fixtures/staged-preflight.json), including 44
transport edges. The recording contains 8,184 cases and preserves the previous
5,719 cases byte-for-byte
([preservation](../metadata-bytes-fixtures/staged-preservation.json)). This proves
the exercised staged paths; arbitrary callback reentry, resource exhaustion and
malformed/dangling native objects remain outside a universal equivalence claim.
