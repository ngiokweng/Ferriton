# Shared ARM operand properties

Primary sources are the pinned sibling Triton checkout: `src/libtriton/arch/arm/armOperandProperties.cpp`, `src/libtriton/includes/triton/armOperandProperties.hpp`, `src/libtriton/includes/triton/archEnums.hpp`, and `src/libtriton/includes/triton/cpuSize.hpp`. No online dependency selection is necessary: this value type uses standard Rust integers and strings. PyO3/serde_json are existing temporary test-bridge dependencies.

The class starts with shift/extend/VAS/register IDs and sizes zero, subtraction false, and vector index -1 (`armOperandProperties.cpp:19-27`). Copy construction and assignment copy all eight fields (`:31-54`). Immediate and register shift setters change distinct storage; changing shift type does not clear either (`:128-142`). Extension and VAS type setters also do not clear associated data (`:145-155`).

Enums have valid IDs shift 0..10, extend 0..8, VAS 0..14. Each setter rejects its LAST_ITEM and larger values before mutation. The characterization adapter limits synthetic enum casts to 0..15, the representable range of these C++ enums, to avoid out-of-range enum-cast undefined behavior. Native register shift values use existing Triton register IDs. Rust stores those IDs as u32.

Extension sources are 8/16/32/64 bits for UXTB/H/W/X and SXTB/H/W/X. `setExtendedSize` first writes `dstSize - sourceBits` as uint32, then rejects values greater than 64, then rejects destinations other than 8/16/32/64. For an invalid extension type it throws before changing the stored size (`:159-191`). Thus destination 0 with UXTB leaves 4294967288 after throwing; destination 9 leaves 1 and throws the size error; destination 73 leaves 65 and throws the overflow error first. A failed setter is not generally atomic.

VAS names and byte sizes (`:77-122`) are fixed lookup tables, with `invalid`/0 at enum zero. `1Q` intentionally returns 8 bytes here. Vector index accepts the whole sint32 range without validation (`:200`); subtraction stores a boolean (`:195`).

The regular Triton Python Register/Immediate wrappers only expose a subset of getters and no property setters (`bindings/python/objects/pyRegister.cpp`, `pyImmediate.cpp`, method tables). A small characterization-only CPython extension links to the exact existing triton.lib/DLL and calls this C++ class directly. It contains protocol marshalling, no ARM-property implementation. Its compiled source/header fingerprints are checked by the adapter against source-lock.json, and every explicit workload is executed twice before recording. Rust production code has no dependency on that helper or the oracle.

Both instruction semantics constructors require symbolic and taint engines: `arch/arm/arm32/arm32Semantics.cpp:126-143` and `arch/arm/aarch64/aarch64Semantics.cpp` constructor. Porting them as an independent concrete interpreter would be a design and scope change, not a faithful isolated class translation.
