# ARM TaintEngine native contract and Rust plan

ADR-048 proposes one callback-free TaintEngine unit for ARM32 and AArch64.
The unit adds parent-register and byte-memory state, pointer-aware queries,
and assignment and union across the existing operand types. It shares the
symbolic registry's modes and updates existing expression handles.

The pinned Triton DLL ran 442 scenarios ten times with identical output,
including 5,822 independent assertions per pass. The adapter also rejected
21 malformed requests consistently. All 26 existing adapters matched their
32,034 cases in both native and Rust replay.
[Validation](taint-engine-planning/validation.json) ·
[Exact observations](taint-engine-planning/observations.jsonl)

## Contract

| Operation | Native behavior |
| --- | --- |
| Register storage | Key on the supplied register's parent ID. Enumerate parent registers through the CPU. AArch64 aliases such as `w0` and `x0` share a flag. `wzr` can taint `xzr` even though the CPU register is immutable. |
| Memory storage | Key on full u64 byte addresses. Range queries use u32 lengths and wrap at the u64 boundary. A default zero-byte access leaves the set untouched and each setter returns its requested flag. |
| Pointer query | Check physical bytes first. If the caller permits pointer taint and `TAINT_THROUGH_POINTERS` is enabled, check the parent flags of the base, index and segment registers. This applies even to a zero-byte access. Raw address queries inspect only the byte set. |
| Generic query or setter | An immediate is always untainted and setting it returns false. Register and memory operands use their typed operations. |
| Register assignment and union | An immediate supplies false. A register supplies its parent flag. Memory supplies its pointer-aware access query. Assignment replaces the destination flag and union keeps the prior destination flag when the source is clear. |
| Memory assignment from memory | Read and write ascending offsets for the source width, including writes outside a narrower destination access. Read source membership live on each iteration. With pointer mode enabled, query the source access again after the writes and taint the full destination if that query is true. That second query can succeed on ordinary tainted source bytes. |
| Memory union from memory | Read and write ascending offsets for the destination width, including reads outside a narrower source access. Apply the same post-write source query in pointer mode. Test destination byte membership without pointer taint for the final return value. |
| Memory assignment from an immediate or register | Replace destination bytes with the source flag. Existing destination byte expressions receive that flag. |
| Memory union from an immediate or clear register | Preserve the memory byte set, return false and clear existing destination byte expression flags. The two native helpers use a comma expression in their final condition. A tainted source register marks the full destination and returns true. |

Memory propagation writes expression flags in a second pass over destination
width. Memory-to-memory assignment sets each current byte expression from
the final membership of its corresponding source byte. Union sets it from
the final membership of the source or destination byte. A pointer-only
assignment can taint the full destination set while leaving every destination
expression flag clear. A source byte beyond the source access width can affect
expression flags independently of the byte set.

Plain setters and register propagation leave expression flags as they were.
Memory propagation skips missing byte owners and leaves replaced owners alone.
If the current array root and a byte entry share an expression, both views
show the updated flag. Propagation allocates no expression IDs, preserves
existing handles and leaves the AST, memory values and register values intact.

The abstract propagation methods reject an immediate destination with native
`TaintEngine::taintAssignment(): Invalid operands.` or
`TaintEngine::taintUnion(): Invalid operands.`. Native construction rejects a
null symbolic engine. The typed Rust constructor takes a registry reference.
The Rust operand enum already guarantees a valid kind for the query and
setter dispatchers. This proposal covers registers from the two ARM CPUs and
the default register placeholders carried by memory operands.

## Proposed implementation

1. Stage the frozen Python adapter in `rust/reference/taint_engine.py` and
   point its DLL loader to this checkpoint's native observer.
   Generate one PyO3 verification crate at `rust/taint-engine-unit`. Record
   the 463 frozen inputs before changing the Rust core. Keep the native oracle
   in the verification path. The original Python tests exercise overlapping
   public APIs on x86 and combine some cases with instruction execution.
   The C++ observer invokes both typed and OperandWrapper entry points on ARM
   and checks both taint state and expression flags.
2. Add a binding-free `TaintEngine` to the shared AST core, in the
   implementation source `rust/ast-foundation-unit/src/port.rs`. Use the
   registry's shared modes and hold the taint sets as `RegisterId` and
   `u64` keys. Use `RegisterSource` explicitly for enumeration. Add direct
   address, register and access operations, with pointer policy explicit
   where needed. Use the existing `OperandWrapper`, `MemoryAccess` and
   `Register` values.
3. Pass the existing `SymbolicRegistry` by reference for propagation. Write
   real `ExpressionHandle` flags through `symbolic_memory_byte` and
   `set_tainted`. Run the address transitions and expression writes in
   separate passes and preserve their order. Use existing workspace
   dependencies and the standard library. Keep unordered enumeration native
   in the typed API and sort only the verifier output.
4. Exercise typed ARM CPU paths for parent aliases, raw and pointer queries,
   width and overlap behavior, expression identity and live array flags.
   Build and exact-diff the adapter. Measure the bridge benchmark, replay the
   shadow modes, and run gate. Replay the retained adapters and run locked
   workspace checks because the shared source is consumed by existing crates.

The proposed unit covers direct engine operations. TaintEngine copy and
assignment of dependencies, Context ownership and callback reentry, and ARM
instruction execution and `ONLY_ON_TAINTED` orchestration have separate
contracts.

## Sources to review before the port

Native paths refer to pinned Triton commit
`0ff0315021c416995e169334b25eb84f818caaeb`.

| Source | Implementation detail |
| --- | --- |
| `src/libtriton/engines/taint/taintEngine.cpp:17–158` | Constructor, parent resolution, range and pointer queries, and operand dispatch. |
| `src/libtriton/engines/taint/taintEngine.cpp:169–256` | Wrapped byte writes and invalid operands. |
| `src/libtriton/engines/taint/taintEngine.cpp:260–401` | Timing and bounds of expression updates. |
| `src/libtriton/engines/taint/taintEngine.cpp:407–568` | Live byte reads across overlaps, width asymmetry, return values and pointer spread. |
| `src/libtriton/context/context.cpp:1183–1358` | Context delegates to the engine. |
| `rust/ast-foundation-unit/src/port.rs:1041` and `:1137` | Shared modes and current byte owner lookup. |
| `rust/ast-foundation-unit/src/port.rs:2007`, `:2148` and `:2191` | Expression query, in-place flag update and memory operand metadata. |

[Hashed source inventory](taint-engine-planning/source-inventory.json)

The analyzer's `start_here` is `taint_engine.py`, the single ready unit in
package `adapter` at wave 0. This is the first bounded wave 3b unit in the
library plan. There are no `keep` or `blocked` units and no dependency fits
rated `none` or `unknown`. The analyzer flags string offsets and unordered
iteration where the adapter uses tuple indexes and key-set checks. Those
operations choose fixed fixture IDs and define no text offsets or output
order. Dynamic types and malformed JSON must still receive the recorded
adapter response.
[Analyzer report](taint-engine-planning/analysis.json)

The rust-anything skill requires approval of this plan and its implementation
unit before bridge generation and recording. The native cases and expected
outputs are ready for that step.
