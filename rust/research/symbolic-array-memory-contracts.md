# Fixed-address symbolic array memory: pinned source contract

Sources are relative to `../Triton`, commit
`0ff0315021c416995e169334b25eb84f818caaeb`. The new observer calls the
pinned native Python Context directly. It serializes results and does not
implement the memory algorithms. See the [repeatable native evidence](../symbolic-array-memory-planning/README.md).

| Source | Contract and implementation risk |
| --- | --- |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:383-388` | Lazily create a volatile expression whose root is ARRAY and whose index width is the CPU GPR width: 32 on ARM32, 64 on AArch64. Enabling the mode alone creates no expression and does not import prior concrete bytes. |
| `symbolicEngine.cpp:859-909` in the same directory | Read concrete memory first even though the array path does not use that value. In array mode, bypass the aligned cache and build cells high offset to low offset. Each cell selects from a reference to the current memory-array expression. Without an LEA, use a GPR-width BV of the numeric address. Add the GPR-width offset; collapse its evaluated value to a BV only when SYMBOLIZE_LOAD is disabled. A single cell is returned directly, otherwise concatenate. |
| `symbolicEngine.cpp:583-625` | Symbolization reads concrete state, allocates and seeds a memory variable, then stores extracted bytes high offset to low offset. The first store lazily allocates the initial ARRAY expression before allocating the first byte expression. Each store references the previous array expression. Update the array owner and the byte table to the same new expression; preserve `Byte reference`, type and one-byte origin. Do not populate an aligned entry in array mode. |
| `symbolicEngine.cpp:1170-1215` | Assignment validates the scalar source width first. Split its current AST into high-to-low byte stores, retaining the source root rather than referencing the supplied expression handle. Do not change that supplied expression's kind/origin. Synchronize the CPU word after installing the byte expressions. The fixed-address assignment overload does not consult SYMBOLIZE_STORE. |
| `symbolicEngine.cpp:123-156` | Range concretization visits increasing wrapped u64 addresses. In array mode, read each concrete CPU byte, append a new `Concretization` store expression with that byte origin, then erase that byte's table entry. Full concretization resets the array owner and clears byte/aligned maps without resetting ID counters or invalidating retained handles. |
| `symbolicEngine.cpp:186-199` | Aligned-cache invalidation returns early in array mode. Array-mode concrete writes and concretization can leave an old aligned entry visible when MEMORY_ARRAY is disabled again. Mode changes do not migrate or clear any state automatically. |
| `symbolicEngine.cpp:226-232,547-549,1231-1248` | The address-to-expression map continues to describe entries inserted by symbolization/assignment; it is not a complete array snapshot. Array-mode concrete writes add stores but erase map entries. `isMemorySymbolized` queries map membership and each stored root's symbolic flag, not the selected array byte. |
| `symbolicEngine.cpp:1316-1340` | A valid memory-variable value update changes the AST pool and writes the variable's original concrete range through Architecture. It does not append a concretization store or clear its table. Width errors precede graph/CPU mutation. |
| `src/libtriton/context/context.cpp:390-432` | Context concrete writes update the CPU first and call engine concretization only after success. Area writes update all concrete bytes before concretizing bytes in increasing order. Concrete clear only changes CPU storage. |
| `src/libtriton/ast/ast.cpp:3057-3099,3128-3191` | Numeric SELECT/STORE overloads convert indexes through BV nodes of the array index width. Store snapshots retain ancestry; SELECT evaluation and symbolization use the existing graph's semantics. Reuse the already ported array factories and caches. A reference to a STORE is an array with zero scalar width. |

The machine-readable [source inventory](../symbolic-array-memory-planning/source-inventory.json)
hashes these files, both CPU backends, all three printers, modes, Python Context
bindings and the selected original tests. Line references above are from the
pinned source, not from a future upstream version.

## Observed consequences

- Writing `0x2211` before enabling MEMORY_ARRAY, then reading symbolically,
  returns zero from a newly allocated empty array while a concrete read still
  returns `0x2211`. Explicit concretization then imports the current bytes.
  A retained pre-concretization read keeps its old array path.
- ARM32 accesses at `0x100000000` and `0` share array indexes, while concrete
  CPU storage and map/origin addresses remain distinct u64 values. All address
  arithmetic outside the array index wraps at 64 bits, including on ARM32.
- Updating a variable after concretizing one byte can make fresh symbolic,
  retained symbolic and concrete reads disagree. The observations retain these
  three views independently. A concrete write can leave a read AST symbolized
  through its array ancestry despite no symbolic map entry at the queried byte.
- Switching back to bitvector mode can expose references to array roots from
  the existing byte map. A one-byte read returns that array reference; a
  multi-byte concatenation fails with
  `ConcatNode::init(): Cannot take an array as argument.` This failure and its
  subsequent state are recorded rather than normalized away.
- A scalar expression assigned from a read keeps its old AST in the stored
  extracts when the supplied expression's root is subsequently replaced.
- With SYMBOLIZE_LOAD enabled, even a fixed numeric address keeps a BVADD
  index unless the existing AST factory optimizes that particular addition.
  Numeric values alone are insufficient for parity: hashes, levels and exact
  SMT/Python/Pcode strings are part of the observations.

The input domain remains finite acyclic graphs, normal allocation, valid ARM
CPU state and no callbacks. The observer bounds sequences to 256 operations;
its longest case appends 128 concrete stores. This is finite evidence, not a
claim of every history or successful native release at arbitrary depth.
Malformed JSON/domain integers are transport failures. Native constructor,
width and mode-transition errors are recorded as their exact native messages.

## Separate scope

Symbolic LEA creation, register decorators, symbolic-address load/store effects,
instruction-associated expressions and access sets, engine copy/removal with
memory owners, native-only area overloads, callbacks, taint and ARM execution
need subsequent characterization. In particular, toggling SYMBOLIZE_STORE in
these fixed-address tests does not establish symbolic-index store semantics.
The selected original `test_symbolic_array.test_8` runs with both ARM fixtures;
the other array tests need x86 execution and/or solver capabilities outside
this checkpoint. No solver backend or generic SMT substitution is introduced.
