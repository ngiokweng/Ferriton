# ARM effective-address source contract

Sources are relative to `../Triton`, commit
`0ff0315021c416995e169334b25eb84f818caaeb`. The planning observer calls the
pinned native Python API and records the resulting ASTs; it does not recreate
the algorithms.

| Source | Contract and implementation risk |
| --- | --- |
| `src/libtriton/engines/symbolic/symbolicEngine.cpp:1262-1302` | `initLeaAst` chooses the address width from the base, then index, displacement, or GPR width; builds PC/base, scaled index and displacement in that order; applies segment sign extension; stores the LEA and optionally refreshes the concrete address. |
| `symbolicEngine.cpp:292-309` | Memory loads/stores add implicit segment, base and index register reads in that order. `ONLY_ON_SYMBOLIZED` later filters unsymbolized reads and unsymbolized LEA operands. |
| `symbolicEngine.cpp:859-921` | Array loads add the byte offset to the LEA (or numeric address), and only collapse the index to a concrete BV when `SYMBOLIZE_LOAD` is disabled. |
| `symbolicEngine.cpp:954-1037` | Array stores use the same high-to-low address path and `SYMBOLIZE_STORE` collapse rule, then synchronize concrete memory and attach the store expression. |
| `src/libtriton/arch/memoryAccess.cpp:14-190` | A memory access owns address, base/index/segment, displacement, scale, PC-relative value and optional LEA. Copying it retains the LEA handle; equality ignores LEA metadata. |
| `src/libtriton/arch/irBuilder.cpp:232-268` | Instruction collection clears LEA nodes; unsymbolized-only collection clears an unsymbolized LEA. A port must model this lifetime boundary rather than cache an address forever. |
| `src/libtriton/arch/arm/arm32/arm32Semantics.cpp` | ARM32 shifted and subtracting indexes, post/pre-index writeback and PC updates feed the symbolic engine. The negative-shift corpus case fixes the subtract operation order. |
| `src/libtriton/arch/arm/aarch64/aarch64Semantics.cpp` | AArch64 extended `wN`/`xN` indexes are sign- or zero-extended before scaling; writeback and load/store expressions are separate symbolic expressions. |
| `src/libtriton/bindings/python/objects/pyMemoryAccess.cpp:302-382` | Python exposes base/index/segment/displacement/scale setters and the LEA getter, but not every C++ field. The Rust adapter must preserve the exposed API boundary. |

Native failures retained by the planning corpus include zero and unaligned
`MemoryAccess` sizes, invalid architecture registers and failed instruction
disassembly. Full dispatch, callbacks, taint, solver/LLVM and engine copying
are separate units.
