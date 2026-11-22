# Triton byte memory source contract

All source paths below are relative to `../Triton` at commit
`0ff0315021c416995e169334b25eb84f818caaeb`. Observations use the pinned
ARM32/AArch64 Python module and its native Context entry points.

| Source | Behavior to preserve |
| --- | --- |
| `src/libtriton/arch/memoryAccess.cpp:24` and `src/libtriton/includes/triton/cpuSize.hpp:25` | Valid access sizes are 1, 2, 4, 8, 10, 16, 32 and 64 bytes. Zero and other unsupported sizes have distinct errors. The address can be unaligned. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:859` | Read the concrete word before checking the aligned cache. An exact cache hit returns the owning expression's current AST. Otherwise visit addresses high to low, emitting a reference for each present byte and a concrete bitvector for each gap. Return a single cell directly or concatenate the cells. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:226,334,341,547,1231` | Missing byte expressions are null. The snapshot contains existing expressions regardless of symbolization. Value queries evaluate the memory AST, while symbolization queries inspect the byte entries. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:583,1316` | Read concrete memory, allocate a memory variable with address and bit width, seed its AST value and write that value to concrete memory. Allocate the optional aligned expression first, then one expression per byte from highest address offset down to zero. Later variable updates validate width before updating the graph and synchronizing concrete memory at the variable's origin. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:1170` | Assignment validates source width before cache or byte mutation. The aligned cache holds the supplied expression. The byte entries extract from the supplied expression's current AST without changing its type or origin. The concrete CPU write happens after the byte expressions are installed. |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:123,138,154,177,186` | Single and range concretization erase byte entries and overlapping aligned entries. Full concretization clears both maps. On aligned insertion, remove overlapping entries before applying the `ONLY_ON_SYMBOLIZED` filter. The filter applies to the aligned entry. |
| `src/libtriton/context/context.cpp:390,401,412,494` | A successful Context concrete write concretizes the affected bytes afterward. A rejected write keeps the symbolic entries. Explicit concrete clear only erases concrete bytes. Engine-internal writes during symbolic assignment and variable updates use Architecture directly. |
| `src/libtriton/arch/arm/arm32/arm32Cpu.cpp:592,678` and `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:603,940` | Both targets use little-endian 64-bit concrete addresses, including ARM32. Address addition wraps at 64 bits. Missing bytes read as zero and oversized values report architecture-specific errors. |

The pinned observations distinguish a read AST retained across concretization
from a fresh read. The retained AST still owns its byte expressions and
evaluates through them. Replacing the AST of an assigned source expression can
change an aligned read without changing the split byte expressions or the
concrete word. Changes to a shared variable can also change a derived
destination's symbolic value while synchronizing only the bytes at the
variable's own origin.

Disabling `ALIGNED_MEMORY` bypasses the cache but leaves entries in place.
An assignment in that mode can update the byte map while retaining a previous
aligned entry, which becomes observable on re-enable. Explicit concretization
invalidates overlapping entries even while the mode is disabled. The overlap
corpus covers both directions, adjacent ranges and the 64-bit address boundary.

Snapshot observations serialize by address and report each expression's ID,
origin, comment, AST text, level, hash, width, symbolization and value. Native
map iteration order is outside the proposed API contract. The existing pinned
Python binding exposes Context APIs for this slice. Separate C++ overloads for
memory-area symbolization and symbolic values, engine copy and memory expression
removal need direct native coverage when scheduled.
