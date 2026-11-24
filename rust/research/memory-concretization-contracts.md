# Callback-aware memory concretization allocation contracts

This source-derived research supports one proposed unit after ADR-077.
Native pin: `0ff0315021c416995e169334b25eb84f818caaeb`. Native citations
below are relative to `rust/oracle-native/triton-pinned/`; Rust citations
refer to the ADR-077 workspace. These are contracts to characterize, not
new native measurements or an implementation-equivalence claim.

## Recommended bounded unit

Make existing `ArmContext::concretize_memory` and its scoped counterpart
allocate lazy ARRAY and `Concretization` STORE expressions through the
existing callback-aware Context allocator. Apply the same staged operation
to `sync_memory`, the automatic tail of `write_memory`, `write_byte` and
`write_memory_area`. These entries share the native byte operation; cover
direct/scoped calls and scalar/byte/area automatic tails in one unit.
Keep public signatures, physical-write sequencing, callback-free registry
operations and explicit seeding APIs separate. No new production crate or
dependency is required.

The native access overload snapshots address and size, then invokes the
address overload in ascending order. Context checks its symbolic engine
before direct concretization. Sources:
`src/libtriton/engines/symbolic/symbolicEngine.cpp:123-150`;
`src/libtriton/context/context.cpp:1039-1048`.
Existing Rust entry points and shared seam:
`rust/arm-context-core/src/lib.rs:848-907,1417-1418,1489-1510`.

Exclude callback-list/mode/Context lifecycle mutation during dispatch,
register concretization, concretize-all operations, public standalone
engine API expansion, instruction effects/attachment, segment arithmetic,
BasicBlock simplification, ARM execution/IR, solver and LLVM. Retain prior
exclusions for allocation failure, ID wraparound, invalidated raw
references, inconsistent private state, cyclic graphs and unbounded
callback recursion. Existing Rust borrow-conflict errors remain outside
native-equivalence claims. SET callback mutation of its const operand is
not exposed by the existing Rust callback API and needs its own decision
before widening this unit's claim.

## Native byte operation and failure boundaries

1. Test array mode and the explicit `array` flag. If both are true, get the
   concrete byte using the **address overload** of the architecture reader.
   This read dispatches GET independently of an outer write's
   `execCallbacks` argument. Sample the byte after GET callbacks finish.
   Sources: `src/libtriton/engines/symbolic/symbolicEngine.cpp:138-142`;
   `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:603-612`;
   `src/libtriton/arch/arm/arm32/arm32Cpu.cpp:592-601`.
2. Only after GET succeeds, obtain the then-current memory array. When it
   is null, allocate a GPR-index-width ARRAY as a VOLATILE expression with
   an empty comment through `newSymbolicExpression`, then install the
   result. Its symbolic callback can reenter and install another array;
   outer success overwrites that nested array, while outer failure keeps
   nested state. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:383-389,393-425`.
3. Construct `STORE(reference(current_array), address, bv(captured_byte,8))`.
   The numeric STORE overload chooses its index width from the current
   array, rather than architecture GPR width. A scalar replacement for a
   lazy ARRAY therefore fails in `getIndexSize` before reserving the
   `Concretization` expression ID. Different valid array widths truncate
   numeric indices according to that width. Sources:
   `src/libtriton/ast/astContext.cpp:971-977`;
   `src/libtriton/ast/ast.cpp:3128-3133,3142-3178,3762-3770`.
4. Allocate a MEMORY expression with exact comment `Concretization` using
   the STORE root. Reserve its ID before symbolic callbacks. Publish only
   after simplification succeeds; failed/null callbacks consume the ID and
   preserve earlier/nested effects. Install the returned expression as the
   current memory array, then set its origin to the original address and
   one-byte size. No eager validation requires a callback replacement to
   remain an array. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:143-144,393-425`;
   `src/libtriton/callbacks/callbacks.cpp:190-204`.
5. Only after this whole array stage succeeds, erase the original address's
   byte-table owner and remove overlapping aligned entries. A failing GET,
   lazy ARRAY callback, STORE construction or STORE callback leaves that
   byte owner untouched except for explicit nested callback effects. An
   already installed scalar replacement succeeds for the current byte,
   then can fail constructing the next byte's STORE after its GET has run.
   In array mode aligned removal is a no-op; in bitvector mode no GET or
   allocation occurs and ordinary overlapping removal applies. Sources:
   `src/libtriton/engines/symbolic/symbolicEngine.cpp:140-150,187-223`.

There is no ONLY_ON_SYMBOLIZED installation filter, instruction metadata,
instruction-vector sweep, implicit effective-address input, or physical
SET in this byte operation. The routine installs a memory-array owner and
erases a byte owner; it must **not** use the existing `install_memory_byte`
helper, which inserts a byte owner.
Sources: `src/libtriton/engines/symbolic/symbolicEngine.cpp:138-150`;
`rust/ast-foundation-unit/src/port.rs:1533-1544`.

## Address-reader trap and callback suppression

The native address reader passes a temporary `MemoryAccess(addr,1)` to GET
callbacks, but subsequently looks up its original `addr` local. A callback
can mutate the temporary access or install an LEA; the callback dispatcher
still performs its LEA refresh, including register callbacks/errors, yet
the physical byte and concretized address stay the original address.
Sources: `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:603-612`;
`src/libtriton/arch/arm/arm32/arm32Cpu.cpp:592-601`;
`src/libtriton/callbacks/callbacks.cpp:209-229`.

This differs from the access overload, which snapshots the callback-mutated
address and size **after** dispatch. Existing Rust `sync_memory` calls
`read_memory(&MemoryAccess::new(at,1),true)`, which delegates to the mutable
access reader and therefore adopts those mutations. The new unit needs a
captured-address byte-read seam: perform existing mutable GET dispatch and
LEA refresh, then read the original physical byte without dispatch. Do not
change unrelated access reads or public `read_byte` semantics implicitly.
Sources: `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:615-632`;
`rust/arm-context-core/src/lib.rs:445-474,894-899`.

GET callbacks suppress nested GET callbacks of the same kind. Suppression
remains set if the callback or LEA refresh throws. Symbolic simplification
callbacks have no corresponding recursion suppression; use bounded explicit
fixture guards. Sources:
`src/libtriton/callbacks/callbacks.cpp:190-229,255-275`;
`rust/arm-context-core/src/lib.rs:334-352,368-400,453-474`.

## Physical write tails

Context performs the complete physical setter before concretizing ascending
bytes. Scalar access writes validate before SET and snapshot their physical
address, size and value before callback dispatch; byte setters similarly
retain the original address/value. Area setters call the byte setter in
ascending order, then Context starts a separate concretization pass. A
physical SET failure prevents the entire outer synchronization pass, even
if an area-write prefix is already physical. A concretization failure leaves
the full successful physical pass plus the successful concretization prefix.
Sources: `src/libtriton/context/context.cpp:390-435`;
`src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:933-974`;
`src/libtriton/arch/arm/arm32/arm32Cpu.cpp:671-712`.

Disabling outer write callbacks disables only that physical SET dispatch;
automatic array concretization still dispatches GET and symbolic callbacks.
An empty area still checks architecture but performs no byte concretization.
Address arithmetic wraps as u64 on both targets. Do not mask ARM32 addresses
to 32 bits. Sources: `src/libtriton/context/context.cpp:412-435`;
`src/libtriton/engines/symbolic/symbolicEngine.cpp:123-150`;
`rust/arm-context-core/src/lib.rs:864-880,1210-1212`.

## Ownership and reentry witnesses required

`newSymbolicExpression` keeps only weak registry membership. Reference ASTs
strongly own their referenced expression; the STORE local `cell` therefore
keeps the captured prior array reachable throughout simplification and the
rest of the byte call, including when the callback returns a replacement
that discards the STORE. The previous global array is released only as the
new successful expression is installed. Avoid retaining every prior array
or byte beyond the native local scope. Sources:
`src/libtriton/includes/triton/symbolicEngine.hpp:78`;
`src/libtriton/engines/symbolic/symbolicEngine.cpp:142-150,423-425,450-484`;
`src/libtriton/ast/ast.cpp:3019-3022,3128-3133`.

Characterize at least: both targets; no/aligned/array/combined modes;
empty/present array; one/many/wrapping bytes; direct/scoped and all write
tails; physical callbacks on/off; later-byte physical mutation during GET;
mutated GET operand and LEA refresh; lazy/STORE callback null and exception;
scalar/wrong-width/alternate-array replacements; nested concretization and
nested allocations; nested state retained on outer failure and overwritten
on outer success; ID consumption; byte-owner removal prefixes; sticky GET
suppression with retry; physical SET failure before synchronization; weak
prior-array/byte-owner expiry after replacement. Explicitly observe the
original STORE and referenced prior expression during replacement callbacks,
then recheck liveness during the next allocation and after return.

Use the current Context allocator and short `current_memory_array` /
`install_memory_array` registry operations without holding registry/CPU/AST
borrows through callbacks. Add only a short erase-only registry seam if
needed; keep standalone callback-free concretization unchanged. Existing
seams: `rust/arm-context-core/src/lib.rs:287-325,616-633,1028-1042`;
`rust/ast-foundation-unit/src/port.rs:1503-1521,1589-1620`.

Any finite corpus establishes only its asserted contracts and exact recorded
observations. It cannot establish complete API or application equivalence.

## Observation transport risks

The analyzer's high-risk sites are the exact-key comparison at
`memory-concretization-planning/adapter/memory_concretization.py:35`
(`unordered-iteration`) and tuple selector lookup at line 37
(`string-offsets`). Dynamic-typing sites are lines 35 and 41. Read these
actual operations rather than treating the analyzer labels as semantics.

- `json.loads` returns a dictionary for a JSON object. Comparing
  `value.keys()` with the nine required decoded names is set equality:
  missing or additional names reject the request, while member order is
  irrelevant. The dictionary-view specification describes keys views as
  set-like. Observation trace rows remain ordered; do not apply key-order
  insensitivity to native callback, allocation or byte ordering.
  Primary sources: [JSON decoder conversion table](https://docs.python.org/3.14/library/json.html#json.JSONDecoder),
  [dictionary view objects](https://docs.python.org/3.14/library/stdtypes.html#dictionary-view-objects).
- `table.index(value[key])` searches a fixed tuple for an equal whole
  selector value and returns its first index, raising ValueError when
  absent. It does not slice the request string or use a character offset.
  Rust UTF-8 versus Python code-point offsets therefore do not apply here.
  Lookup after JSON decoding accepts escaped spellings of an otherwise
  equal selector or key. Primary source:
  [sequence operations](https://docs.python.org/3.14/library/stdtypes.html#common-sequence-operations).
- Flags use `type(item) is int`, not `isinstance(item,int)`. JSON `true` and
  `false` decode as booleans; booleans are an integer subtype but their
  exact type is not int, so they reject. Likewise `0.0`, `0e0` and an
  overflowed floating exponent are not integer tokens; plain integer `-0`
  decodes to int zero and is accepted. The stage flag accepts 0, 1 or 2;
  optimized, prepopulate and enabled accept only 0 or 1. Preserve this
  token distinction instead of coercing booleans or numeric strings.
  Primary sources: [JSONDecoder](https://docs.python.org/3.14/library/json.html#json.JSONDecoder),
  [numeric types](https://docs.python.org/3.14/library/stdtypes.html#numeric-types-int-float-complex),
  [type](https://docs.python.org/3.14/library/functions.html#type).
- Repeated JSON object names use the last name-value pair. Compare decoded
  names: `"arch"` and `"\\u0061rch"` are the same key, so the later value
  wins before the exact key-set check. Do not reject duplicates, count raw
  member names or normalize these inputs out of the recording. Primary
  source: [repeated names](https://docs.python.org/3.14/library/json.html#repeated-names-within-an-object).
  The retained interpreter's `Lib/json/decoder.py:137-220` decodes every
  key with `scanstring`, accumulates ordered pairs, then calls `dict(pairs)`;
  `Lib/json/__init__.py:303-343` documents default integer/float parsing.
  These paths are beneath
  `rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/`.
- The adapter catches TypeError, ValueError (including JSONDecodeError)
  and RecursionError into its exact `"invalid request"` JSON-string
  rejection. Native errors are ordered trace data from the DLL and are
  separate from transport rejection. There is no adapter regex or
  application text pattern. The JSON library's internal parser regexes
  are not patterns to reimplement as part of the Rust observation port.

## Current observer coverage and implementation additions

The new observer snapshots physical bytes, byte-owner IDs, sorted live weak
registry membership, next expression ID, current array ID and aligned keys
at GET, SET and symbolic visits. Its `scalar`/`extension` paths and
`nested_retained`/`nested_dropped` paths provide useful liveness evidence.
The model independently checks selected final memberships and consumed
IDs; unasserted complete visit rows remain native regression evidence.
Sources: `memory-concretization-planning/native/observe.cpp:99-120,173-205`;
`memory-concretization-planning/corpus.py:180-218`.

Do not claim that this independently models every temporary lifetime. Seed
expressions are held in `kept` until fixture destruction, and the fixture
does not attach a separately observed weak variable exclusively to a
discarded prior-array or detached STORE graph. Implementation should add
focused native/Rust witnesses that release an external owner during a
callback and assert the captured prior array/variable stays alive while
the original local STORE exists, then expires at the native boundary when
a replacement drops that graph. Observe the next allocation as well as
post-return state to catch accidental over-retention. Also assert that a
byte owner is still live during that byte's allocation callback and is
erased only after success, with no prior-byte local retained into the next
iteration. The existing observer may record portions of these facts but
is not a substitute for explicit independently derived lifetime assertions.

The observer's `clear` mode deliberately calls the already supported
`concretizeAllMemory` inside a callback. This is nested symbolic state
mutation, not callback-list, mode or Context lifecycle mutation. Its
snapshots temporarily copy engine owners but destroy the copies before
callback execution resumes; they must not be stored across callbacks in a
future port of the fixture. Vector/pointer pairs compare the two native
area overloads; Rust has one byte-slice API, so do not advertise two newly
ported public Rust overloads merely because the observation selectors
cover both native signatures.
