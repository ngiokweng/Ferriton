# Native sparse memory range contracts

Primary source: pinned Triton revision `0ff0315021c416995e169334b25eb84f818caaeb`.

- `src/libtriton/context/context.cpp:482-502`: both MemoryAccess and raw range
  definedness/clear overloads check architecture and delegate directly to CPU.
  They do not check symbolic engines or concretize symbolic bindings.
- `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:1324-1350` and
  `src/libtriton/arch/arm/arm32/arm32Cpu.cpp:817-843`: definedness requires every
  byte to exist in the sparse map, even if its value is zero. An empty range
  returns true. Clearing erases existing physical entries only; holes are legal,
  and exclusive tags are untouched. Unsigned base-plus-index arithmetic wraps
  at 64 bits on both CPUs, including ARM32.
- `src/libtriton/context/context.cpp:354-380,412-428`: sparse inspection and
  area reads/writes use the selected CPU. Writes subsequently concretize the
  range, so a missing symbolic engine can fail after physical state commits.
  Clears and definedness do not dispatch concrete callbacks.

The new observer calls the omitted public raw clear/query overloads directly;
it does not implement memory semantics. Existing independently built observers
provide sparse snapshots, exclusive tags and engine removal without modifying
their code or the pinned original. Python fixture snapshots sort membership;
native hash-map traversal order remains outside the retained contract.
