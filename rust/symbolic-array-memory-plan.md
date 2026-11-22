# Fixed-address SymbolicEngine array memory: one-unit proposal

ADR-037 is the native planning checkpoint following the completed byte-memory
unit ADR-036. This proposal awaits approval of its boundary and first Rust
implementation unit. The target remains a binding-free ARM32/AArch64 library
using the pinned Triton oracle. [Native evidence](symbolic-array-memory-planning/README.md)
and [source risks](research/symbolic-array-memory-contracts.md) define the contract.

## Next unit and order

| Order | Unit | State / scope |
| --- | --- | --- |
| Prior dependencies | All 55 AST kinds, registry, path state, ARM registers, byte memory and aligned cache | Already implemented; preserve their implementations, recordings and generated facades. |
| Next, wave 3a | **`symbolic_array_memory.py`** | The single proposed unit: fixed numeric address MEMORY_ARRAY state, lazy allocation, reads, symbolization, scalar assignment, concrete writes/concretization and mode transitions. Extend the existing registry, not a separate engine. |
| Later wave 3a | Effective addresses / symbolic index and instruction effects | Characterize LEA construction, decorators, SYMBOLIZE_LOAD/STORE with real symbolic addresses, implicit reads and instruction effects before a separate plan/approval. |
| Later wave 3a | Memory owner copy/removal and remaining native area overloads | Direct native adapters are still needed. Existing registry clone behavior is not evidence of full engine-copy parity. |
| Waves 3b–6 | Taint, callback/Context orchestration, ARM execution and unified library | Remain downstream. Solver/LLVM and extra release platforms retain separate capability decisions. |

The analyzer's unfiltered `start_here` suggestions are numeric, concrete CPU,
symbolic registers, Instruction, AST arrays, PathConstraint, PathManager,
predicates, statements and bitvectors. Those ten adapters are already ported.
The checked map has **20 existing ports and exactly one unported adapter**,
`symbolic_array_memory.py`: package `reference`, wave 0 within that adapter
package, readiness **81**, priority **55**, 142 code lines, one bridgeable
`scenario` export and a PyO3 bridge. This Python adapter inventory does not
measure remaining Triton C++ engine or instruction coverage.

The analyzer reports no kept/UI or blocked Python adapter units. Its unknown
dependencies are `triton` and sixteen native `*-oracle` helper modules, all
verification infrastructure. The proposed unit directly imports only `triton`,
whose crate fit is unknown: it supplies the existing pinned test oracle, not
a new production dependency. Production behavior will use the already present
AST array implementation, shared cores, standard collections and existing
`num-bigint`/`num-traits`. No new crate, backend or hand-built replacement is
proposed. Broader ARM execution remains blocked on its unimplemented engines.

## Proposed implementation boundary

Extend `SymbolicRegistry` in `ast-foundation-unit/src/port.rs`, compiled by the
same binding-free `ast-foundation-core`. Add an optional owning handle to the
current memory-array expression. Lazily initialize it with ARRAY of the CPU's
GPR width, allocate it through the existing expression registry and preserve
the native expression IDs, comments and origins through every store chain.

Support fixed-address versions of the existing memory APIs in array mode:

- Memory AST/value reads, using the supplied CPU for the initial concrete read
  and architecture width, bypassing aligned entries. Preserve the numeric
  SYMBOLIZE_LOAD index shape, factory optimizations and all three printers.
- Memory symbolization and scalar-expression assignment. Preserve high-to-low
  byte insertion and allocation order, original source-root sharing, CPU
  synchronization and byte-map owners that are arrays of scalar width zero.
- Single/range/all concretization and Context-style scalar/area concrete
  writes. Concretization in array mode must receive the actual CPU state to
  append stores of current concrete bytes. A failing CPU write must keep the
  array, maps and counters unchanged.
- Enabling/disabling MEMORY_ARRAY, ALIGNED_MEMORY, ONLY_ON_SYMBOLIZED,
  AST_OPTIMIZATIONS and fixed-address SYMBOLIZE_LOAD/STORE. Preserve stale
  aligned entries and mixed array/bitvector table behavior across mode changes;
  report native failures rather than silently clearing or converting state.
- Retained AST/expression handles, live-variable updates, map snapshots, IDs,
  values, widths, array/symbolic flags, hashes, levels and exact text. Compare
  maps by address membership; native unordered-map iteration is not a new
  ordering contract.

The existing byte-only read methods take `&self`, and its concretization
methods do not receive a CPU. Array reads can allocate expressions and array
concretization reads concrete bytes. Update those typed signatures and every
workspace/standalone consumer explicitly; keep one CPU source of truth and do
not fabricate zero-valued memory or retain a CPU borrow in the AST core. Extend
`MemoryState` or combine its existing interface with CPU register metadata to
obtain the actual GPR width. Any raw byte-table erasure helper needed internally
must be named and scoped separately from full native concretization. Review
the actual call sites before selecting the smallest coherent signature change.
Generated Python exports and all existing adapter JSON shapes stay compatible.

Reuse ARRAY/STORE/SELECT, numeric, expression and reference implementations
already proved in the graph. An array reference can occur in a byte table after
a mode switch, so do not assume every table root has eight scalar bits. The
[source contract](research/symbolic-array-memory-contracts.md) lists exact pinned
locations and risks for lazy construction, read order, stores, cache behavior,
mode transitions, width conversion, variable synchronization and errors.
Read these and the analyzer's dynamic-typing, integer and exception locations
in `reference/symbolic_array_memory.py:20,29,40-42,55` before porting.

This proposal covers MemoryAccess inputs with fixed numeric addresses and no
preexisting LEA. It does not silently add effective-address algorithms,
symbolic-address stores, instructions, callbacks, simplification services,
taint or unobserved native overloads. Preserve the existing finite acyclic,
normal-allocation domain. No known difference or tolerance is accepted.

## Native evidence and implementation checks

The checkpoint records **158 scenarios** (79 per ARM target), each executed
ten times with exact agreement: **2,932 operations per corpus run**, 1,212
independent expected-value/shape/failure-state assertions and **nine exact
error messages**. It includes all eight access widths (1, 2, 4, 8, 10, 16, 32,
64 bytes), both optimization settings, lazy reads, snapshots, live variable
updates, overlaps, 32/64-bit boundaries, 128-store histories, mode transitions,
all three printers and eight malformed requests. The three applicable original
test method bodies pass twice per ARM target using the documented fixture
changes. All **30,221 retained native cases**, 39 locked original source hashes
and **834 prior artifacts** remain exact. The original tracked worktree is clean.

After approval:

1. Bridge `symbolic_array_memory.py` into a new `symbolic-array-memory-unit`;
   record generated edge inputs plus this checkpoint's `inputs.jsonl` before
   editing production Rust. Retain the native observations and original tests;
   do not change recordings to fit a port.
2. Implement the shared model and explicit CPU/signature integration. Keep new
   generated bindings tool-owned; add the workspace member and verification
   feature wiring following the existing memory/register facades. Use the
   original C++ memory/AST source for meaningful source-size/error audits.
3. Add focused typed Rust tests in the shared port for native quirks and error
   state. Add a binding-free consumer using each real ARM CPU. Check mixed
   modes, u64 concrete versus 32-bit array aliasing, IDs, retained reads,
   symbolized ancestry, old aligned owners and failed writes. Its normal
   dependency closure must exclude Python, JSON observation and Triton runtime.
4. Rebuild and replay all twenty retained facades and the new one exactly.
   Run new and directly affected gates (including foundation/array and prior
   byte memory), build/diff/bench and every shadow mode with a kill switch.
   Report bridge-inclusive timings; do not infer a typed-core speedup.
5. Run locked workspace and standalone-consumer fmt/check/clippy/tests/release.
   Run binding-free tests without verification feature unification. Exercise a
   deep array-store/reference history and retained snapshots, traversal,
   evaluation, printing and release on a 256 KiB stack in a release subprocess;
   aim for 20,000 nodes using the existing graph lifetime strategy, without
   claiming arbitrary native histories. Audit original, baseline, recordings
   and generated files again.
6. Require `gate` to pass and exact N/N diffs, then report the one-unit
   implementation checkpoint and wait before the next unit. A slower bridge
   result must be disclosed, not hidden by wiring it into production callers.

No new Rust port, scaffold, benchmark, diff or gate is claimed by ADR-037.
Historical ADR-036 Rust results remain in their original evidence files.
