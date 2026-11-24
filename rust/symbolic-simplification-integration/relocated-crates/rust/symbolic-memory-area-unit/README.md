# ARM symbolic memory-area API

ADR-047 implements the user-approved [ADR-046 plan](../symbolic-memory-area-plan.md)
on the existing binding-free `SymbolicRegistry`. The generated PyO3 module is
a differential verification adapter; production methods share the graph,
concrete CPU storage and modes already used by the other engine APIs.

| Typed API | Contract |
| --- | --- |
| `symbolize_memory_area(cpu, address, size)` | Ascending wrapped byte addresses; a fresh independent 8-bit memory variable with an empty alias for each byte. Returns `Result<(), String>`. |
| `symbolic_memory_area_value(cpu, address, size)` | Consecutive symbolic byte values in a single allocated vector, preserving per-byte modes and first-error order. |
| `is_memory_range_symbolized(address, size)` | Any symbolized byte-table expression in the wrapped u32-length range, without allocating a lazy root. The existing access query delegates here. |
| `concretize_memory_byte_with_array(cpu, address, array)` | Explicit array-store flag; false erases the byte owner without reading CPU memory or changing the array root. |
| `concretize_memory_with_array(cpu, memory, array)` | Applies that flag to an access in ascending byte order. Existing default methods continue to store concrete bytes into the array. |

Lengths for symbolization/reads are native `usize`; range queries use `u32`.
The 129-byte fixture bound is not imposed on production callers. Tests also
exercise 257-byte ranges and an area-generated history over 20,000 levels.
Empty operations allocate no root or IDs. Earlier byte mutations remain if
a later CPU read fails.

The port preserves separate byte and aligned allocations, full u64 keys and
variable origins versus GPR-width array indexes, old ASTs after repeated
symbolization, stale aligned owners across mode switches, and native array
history symbolization. An array can retain symbolic values after its byte
map is erased with `array=false`. A range query reads the byte expressions'
symbolized flags, including dependencies in their STORE histories.

## Evidence and reproduction

The initial 483 cases were recorded before production edits, including the
frozen 272-input native plan and generated edge inputs. Ten supplemental JSON
numeric cases were recorded before fixing the adapter's integer `-0` handling;
all initial cases remain identical. The final adapter matches 493/493 and
passes all twelve gate checks. The native planning fixtures cover
250 scenarios, ten identical runs each, with 11,810 independent assertions.
The [validation report](validation.json) contains the full retained replays,
affected gates, shadow modes, locked workspace checks and benchmark results.
The [preservation audit](../symbolic-memory-area-integration/README.md) keeps
the exact approved before/after changes and prior artifact fingerprints.

All 25 retained adapters freshly match 31,541/31,541 cases in native code and
Rust. Nineteen affected adapters pass 12/12 gate checks. Each of old, shadow,
new and original-override modes matches 493/493 with zero mismatches. The
workspace test suite passes all 585 tests, including seven binding-free
memory-area consumer tests. The full reference map contains 26 adapters and
32,034 recorded cases.

Locked workspace formatting, check, Clippy with warnings denied, tests and
release build all pass. The final bridge-inclusive benchmark on 493 cases
measures 835,113.66 ns native versus 703,333.87 ns Rust per case, 1.19x.
The earlier [483-case run](../symbolic-memory-area-integration/initial-validation.json)
measured 503,502.82 ns versus 512,362.69 ns, 0.98x (Rust slightly slower).
These measurements include fixture work, JSON serialization and the Python
bridge; they do not establish stable acceleration of the typed core or ARM
instruction execution.

Reproduce the implementation checkpoint from the repository root:

```powershell
python rust/symbolic-memory-area-unit/verify.py
```

The original Python binding does not expose these area overloads, so their
characterization suite is the C++ observer linked to the pinned original.
The [typed consumer tests](../ast-foundation-core/tests/symbolic_memory_area.rs)
call the public Rust API on both real CPU cores, independently of JSON/native
observations. They also instrument `MemoryState` to check failure order and
the absence of CPU reads when the array-store flag is false. The normal AST
core dependency tree has no Python, PyO3, JSON or oracle dependency.

The verification adapter preserves Python's distinction between the integer
token `-0` and floating tokens such as `-0.0`. It inspects the raw JSON token
only when an unsigned field parsed as floating zero; ordinary integer fields
use the existing fast path. Escaped field names are decoded by serde_json.
This affects verification transport only; the production API takes typed
unsigned integers.

The original source, native recordings, old wrappers and the frozen planning
evidence are preserved. Use the implementation verifier above for this
checkpoint; the old planner intentionally validates its preimplementation
baseline. Taint, callbacks/reentry, ARM instruction execution, solvers and
LLVM remain separate units.
