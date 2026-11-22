# SymbolicEngine memory-area overloads

ADR-046 completes the native planning checkpoint after ADR-045. The next
proposed implementation unit is the callback-free ARM32/AArch64 memory-area
API on the existing `SymbolicRegistry`. It also exposes the native array-store
flag on the already implemented byte/access concretization operations.
Approval of this concrete unit is pending; no Rust implementation or generated
bridge is added by this checkpoint.

## Native evidence

The observer links the existing Triton DLL at
`0ff0315021c416995e169334b25eb84f818caaeb`, without modifying the original.
There are **250 native scenarios**, each executed ten times identically,
with **1,210 observation rows and 11,810 independent assertions** per corpus
pass. Another 22 malformed requests have a stable adapter rejection.
The matrix covers both ARM CPUs and bitvector, aligned, array, array+aligned
and array+AST-optimization/ONLY_ON_SYMBOLIZED/SYMBOLIZE_LOAD configurations.
Lengths are 0, 1, 3, 5, 17, 65 and 129 bytes; boundary symbolization also starts
at `0xfffffffe`, `0x100000000` and `0xfffffffffffffffe`.

[Validation](symbolic-memory-area-planning/validation.json) freshly replays
all 25 existing adapters: **31,541/31,541 native cases and 31,541/31,541 Rust
cases** match. All 1,590 preexisting baseline files and the 39 source-lock
entries retain their hashes. The original tracked worktree is clean and its
full preexisting status remains unchanged. The [native checkpoint](symbolic-memory-area-planning/README.md)
contains the sources, inputs, exact observations and reproduction commands.

## Required contract

| Native operation | Behavior to preserve |
| --- | --- |
| `symbolizeMemory(u64 address, usize size)` | Walk increasing byte addresses with u64 wrap. Invoke the existing one-byte symbolization separately at each address, with an empty alias. Allocate one new 8-bit memory variable per byte, with its full u64 origin and its current concrete CPU byte. The native return type is void. |
| `getSymbolicMemoryAreaValue(u64 address, usize size)` | Read consecutive bytes through `getSymbolicMemoryValue(u64)`, preserving per-byte mode behavior, low-u8 results and first-error order. This is a sequence of byte reads, not one large scalar access. |
| `isMemorySymbolized(u64 address, u32 size=1)` | Return true if any byte-table expression in the wrapped range is symbolized. Do not replace this with a concrete-value comparison or an inspection of only the current array selections. This query allocates no array root. |
| Zero-length operations | Area symbolization and reads do nothing and allocate no IDs or root; the query returns false. A default `MemoryAccess` also carries zero bytes for the existing access concretization/query overloads. |
| `concretizeMemory(byte/access, array=false)` | Erase byte-table entries and invalidate aligned entries where the current mode permits. Preserve the array root and counters and do not read CPU memory for an array store. Current array reads may remain symbolized and retain their old values after the byte map is empty. |
| `concretizeMemory(byte/access, array=true)` | Keep the existing default: in array mode, import each current concrete CPU byte into a new STORE expression in increasing-address order, then erase its byte entry. Old retained reads keep their earlier roots. |

These APIs accept lengths such as 3, 5 and 65. `MemoryAccess::new(address,
size)` accepts only its fixed byte widths and rejects zero; constructing one
large access would change the contract. The test adapter's 129-byte bound
limits fixtures only, not the proposed production API.

### Allocation, ownership and mode distinctions

- In ordinary bitvector mode, area symbolization assigns expression IDs in
  increasing address order, one expression per byte. With ALIGNED_MEMORY it
  creates a separate aligned one-byte owner before each byte expression,
  so expression IDs advance twice per byte. It does not make one area-wide
  variable or aligned owner.
- In array mode, the first nonempty operation that needs the array creates
  its zero root. Each symbolized byte appends a STORE expression; its byte
  table entry owns that expression, whose scalar width is zero. Array indexes
  use the CPU GPR width while table keys and variable origins remain u64.
- A nonempty area read in an otherwise untouched array engine returns zeros,
  regardless of existing concrete CPU bytes, and allocates just the lazy root.
  A second read reuses it. An empty area read allocates nothing.
- Symbolizing an area again makes fresh variables from the current physical
  bytes. Retained old byte ASTs still follow the old variables. Updating those
  old variables changes the physical bytes but does not replace the new byte
  mappings or their symbolic values. A subsequent current-variable update
  synchronizes its own byte as usual.
- An array byte expression can still be symbolized because its STORE history
  references earlier variables, even when the currently selected byte is a
  concrete constant. In the sparse fixture, replacing one cell with a constant
  and concretizing the other symbolized cell leaves the range query true in
  array mode and false in bitvector mode. Preserve this native distinction.
- Area reads use single-byte operations. Switching an array-backed byte table
  to bitvector mode can still return those cells' low-u8 evaluations; do not
  apply a multi-byte CONCAT rejection to the whole area. An old four-byte
  aligned owner survives the array-mode writes; repairing the three covered
  bytes in bitvector mode invalidates it and leaves three one-byte aligned
  owners. The fourth byte remains independently owned.

The observer reads unswept weak tables, live variable metadata, strong byte
and aligned owners, root/counters before and after reads, concrete bytes,
symbolic values, range queries and retained ASTs. Maps are sorted for
deterministic comparison; native unordered-map iteration order is not a new
cross-platform API guarantee. All operations are callback-free. No intended
behavior difference or tolerance change is proposed.

## Proposed single implementation unit

1. Copy the frozen adapter to `rust/reference/symbolic_memory_area.py`, retaining
   the native DLL only as a characterization dependency. Generate one PyO3
   verification crate at `rust/symbolic-memory-area-unit`; record all 272
   frozen inputs before editing production code. Keep the existing recordings
   and generated wrappers intact.
2. In the shared `ast-foundation-unit/src/port.rs`, add typed
   `symbolize_memory_area(cpu, address: u64, size: usize) -> Result<(), String>`
   and `symbolic_memory_area_value(cpu, address: u64, size: usize) ->
   Result<Vec<u8>, String>`. Loop through the existing byte operations and
   use wrapped u64 addresses. Preserve the first error and any preceding
   mutations. Allocate the read result once. Do not add an independent engine
   representation or one large `MemoryAccess`.
3. Add `is_memory_range_symbolized(address: u64, size: u32) -> bool`, then
   delegate the current access query to it. Preserve the byte-table predicate
   and short circuit. Expose the existing concretization array flag through
   explicit typed byte/access methods such as `concretize_memory_byte_with_array`
   and `concretize_memory_with_array`. Keep the current convenience methods'
   default behavior. Reuse the existing store/erase/invalidation helpers;
   `array=false` must not allocate or replace the root.
4. Keep these methods on the binding-free core. The new adapter may reuse
   the existing verification-only `observe_copy()` weak snapshot to observe
   counters and owners, but production calls must not depend on JSON, Python,
   the fixture names, or the original DLL. Reuse `MemoryState` and both existing
   CPUs. No new production crate dependency, unsafe code or raw CPU pointer
   is needed.
5. Add focused typed Rust tests on both CPUs for zero/non-access lengths,
   variable origins/IDs, aligned allocation order, concrete/symbolic/retained
   divergence, array query history, explicit flags, mode transitions and
   wrapped addresses. Exercise a long area-generated array history and its
   release using the existing 256 KiB stack boundary. Characterization is the
   differential proof; the Rust tests should verify the public typed behavior.
6. Build, exact-diff, benchmark including the bridge, replay shadow modes and
   gate the new unit. Rebuild the shared-source consumers, replay all retained
   adapters and affected gates, and run locked workspace formatting, check,
   Clippy, tests and release build. Report any performance regression and stop
   at the implementation checkpoint. Only a passing gate completes the port.

## Source risks to read before implementation

Native paths are relative to the pinned Triton checkout.

| Source | Rule or risk |
| --- | --- |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:334-356` | Byte reads narrow to u8; area reads reserve once and call them in increasing address order. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:575-629` | Area symbolization delegates to the one-byte overload; scalar symbolization creates the variable, aligned entry and byte/array owner in that order. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:1231-1249` | The query uses u32 length, wrapping address arithmetic and the byte expression's symbolized flag. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:123-150,186-222` | Concretization's array flag guards only the store; array mode separately suppresses aligned invalidation. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:859-909` | Exact aligned hits, array roots, byte references and the single-byte path have different reconstruction behavior. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:1311-1338` | Updating a retained old variable still synchronizes its original physical byte. |
| `src/libtriton/arch/memoryAccess.cpp:17-43` | Default zero-byte metadata versus explicit fixed-width validation. |
| `rust/ast-foundation-unit/src/port.rs:1149,1239-1275` | Current query requires an access and current public concretization always chooses the default array store. |
| `rust/ast-foundation-unit/src/port.rs:1408-1471` | Reuse scalar/byte value reads and scalar symbolization rather than duplicate the graph/mode logic. |

Review the full hashed [source inventory](symbolic-memory-area-planning/source-inventory.json).
The Python adapter analyzer reports dynamic input typing, integer semantics,
exception handling and unordered iteration at `symbolic_memory_area.py:30-40`.
The set operation validates request keys; it does not emit output ordering.
Validate Python integers before narrowing to u64/usize. The native fixture
transport is a stdlib `ctypes` DLL call and never a production Rust dependency.

## Order and approval

The analyzer has one package (`adapter`), one ready, bridgeable `scenario`
export and one `start_here` unit, `symbolic_memory_area.py`, at wave 0.
There are no analyzer `keep` or `blocked` units and no dependency with fit
`none` or `unknown`. This is a single bounded wave-3a extension of the current
registry and uses the existing Rust graph, CPU and mode dependencies.

The Python binding exposes neither area symbolization nor symbolic area
reads nor the arbitrary-length range query. Existing Python scalar tests
cannot directly capture these native overloads; the C++ fixtures provide
their characterization suite. The retained adapter replays include the
previous scalar, array, copy and removal contracts.

Claim `codex-symbolic-memory-area-plan-2026-11-22` completes native planning
only. The rust-anything skill requires approval of this concrete plan and its
first unit before bridge/record and Rust implementation. Later taint,
callbacks/reentry, instruction semantics, solvers, LLVM and cross-architecture
assignment of a populated old array remain separate boundaries.
