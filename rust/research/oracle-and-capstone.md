# Triton source oracle and Capstone behavior

## Source of truth

The checkout used for this port is Triton commit `0ff0315021c416995e169334b25eb84f818caaeb` (`git describe`: `v0.9-836-g0ff03150`), with `.build_number` equal to `1599`. The installable `triton-library==1.0.0rc4` wheel also reports build `1599`, but this is not sufficient to establish source identity: the checked out `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp` contains an AArch64 post-index immediate widening path that is not safely inferred from the build number. All characterization and differential runs must import `rust/oracle-native/triton.pyd` and assert that `Path(triton.__file__).parent` is `rust/oracle-native`.

## Rebuilding the oracle on Windows

`rust/oracle-native/build.ps1` performs an isolated local-source build and leaves the Triton checkout unchanged. It fetches Capstone tag `5.0.7` at commit `52c66920fc7bfa15fd9626dfd9f646c698aaa99b`, builds the full-detail ARM and ARM64 Capstone library, and configures Triton with Z3, Bitwuzla, LLVM and Boost disabled. These options preserve the architecture/decode/CPU APIs needed for the AArch64 CPU unit; solver and LLVM behavior are outside the current unit. Triton's CMake project explicitly requires Capstone 5 or newer (`src/libtriton/CMakeLists.txt`, `find_package(CAPSTONE 5 REQUIRED)`) and links the user-specified library.

The Windows build is feasible using Visual Studio Build Tools 18, its bundled CMake/MSBuild, and Python 3.14 Development files. The checked build completed the full `python-triton` target and loaded the resulting module with `VERSION.BUILD == 1599`. CMake status output reported Capstone 5.0.6 when the old cache was reused, despite the configured library/include paths being the checked-out 5.0.7 source; reruns should use a fresh build folder or clear cached `CAPSTONE_VERSION_HEADER` when changing Capstone prefixes. The supplied script uses new, versioned output directories to avoid this stale-cache trap.

To run the build:

```powershell
.\rust\oracle-native\build.ps1 -TritonRoot C:\Users\jason\Desktop\A\github\Triton -PythonExe C:\Python314\python.exe
```

For any oracle process, put the module directory first on `PYTHONPATH` (or put it on `sys.path` before importing `triton`) and check its resolved path. Triton build number is useful as a secondary assertion, not a source fingerprint.

## Native CPU seam

An executable probe can link directly to the just-built `triton.lib` import library and load its sibling `triton.dll`. Include paths are `src/libtriton/includes` and `triton-build/src/libtriton/includes`; the generated `config.hpp` and `version.hpp` must come from the build tree. This is the right way to test CPU details not represented in the Python wrapper, without adding a product API. The public headers expose `AArch64Cpu::clear`, copy construction, concrete register/memory access, and exclusive-memory methods (`aarch64Cpu.hpp`); the common `CpuInterface` defines the related contract (`cpuInterface.hpp`).

Important observed source semantics for native probe cases:

- `AArch64Cpu::clear()` erases concrete memory and zeros register backing storage, but leaves `exclusiveMemoryTags` untouched (`aarch64Cpu.cpp`, `clear()` around line 142). Copy construction does copy that tag set (`copy()` around line 62). Probe both cases explicitly.
- Each exclusive tag covers every byte in the supplied `MemoryAccess`; overlap, partial-range queries, clear, and remove should be compared (`isMemoryExclusive()` and `setMemoryExclusiveTag()` around lines 1297–1321).
- AArch64 `Wn` and `Xn` share storage; `Wn` reads/writes the low 32 bits. `WZR`/`XZR` reads zero and ignores writes. `C`, `N`, `Z`, and `V` are bits 29, 31, 30, and 28 of `SPSR`, respectively (`get/setConcreteRegisterValue()` around lines 646–1282). Test each alias independently and after `clear()`.
- `Context::reset()` invokes `clearArchitecture()` and therefore `cpu.clear()`, then clears callbacks and modes (`context.cpp` around lines 591–599). It does not reconstruct the CPU. Thus exclusive tags also survive reset in this source revision.

## Rust Capstone binding

`capstone` 0.14.0 depends on `capstone-sys` 0.18.0. The latter vendors Capstone **5.0.6** in its crate source (`capstone/CMakeLists.txt` and `capstone/include/capstone/capstone.h`) and compiles that C code itself from its `build.rs`. Triton's `vcpkg.json` pins Capstone **5.0.7**. The C API major/minor is 5.0 for both, but ARM disassembly metadata and text may change between patch versions. Pin Rust and oracle to the same source when possible, or treat every mismatch as a behavior difference and preserve bytecode-driven regression cases.

The Cargo `capstone` crate's default features enable `full` and every architecture. For an ARM-only build, use `default-features = false`, enable `std`, `arch_arm`, and `arch_arm64`, and explicitly enable **`full`**. `capstone-sys/build.rs` defines `CAPSTONE_DIET` without `full`; in diet mode mnemonic/group/access detail can be absent and is not equivalent to Triton's `cs_option(..., CS_OPT_DETAIL, CS_OPT_ON)` with the full library. The safe API exposes AArch64 operand details (`Arm64InsnDetail`, `Arm64Operand`, `Arm64OperandType`), flags, condition codes, shifts/extensions, VAS, and instruction groups in `src/arch/arm64.rs`; `Capstone::reg_name` and `insn_name` are preferable to formatting Rust enum debug names when output must match Capstone text.

Triton's disassembly adapter adds behavior on top of Capstone: it sets the instruction address from PC when address is zero; it formats mnemonic and operand string with a single intervening space; it marks RET and jump-group instructions as control flow; it maps architecture-specific instruction IDs; treats MOVN/MOVZ aliases specially; assigns inferred memory operand sizes and extensions; and can reject unsupported operand types (`aarch64Cpu.cpp`, `disassembly()` around lines 369–600). Matching raw mnemonic/op-string alone is not enough to establish Triton instruction behavior.

Primary sources:

- Triton source: `src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp`, `src/libtriton/arch/arm/aarch64/aarch64Specifications.cpp`, `src/libtriton/includes/triton/aarch64Cpu.hpp`, `src/libtriton/includes/triton/cpuInterface.hpp`, `src/libtriton/context/context.cpp`, `src/libtriton/CMakeLists.txt`, `setup.py`, `vcpkg.json`.
- Capstone 5.0.7 source release: <https://github.com/capstone-engine/capstone/tree/5.0.7> and `include/capstone/capstone.h`, `CMakeLists.txt` at that tag.
- Rust binding source and documentation: <https://docs.rs/capstone/0.14.0/capstone/>; <https://github.com/capstone-rust/capstone-rs/tree/master/capstone>; vendored system crate source `capstone-sys-0.18.0/build.rs`, `capstone/CMakeLists.txt`, and `src/arch/arm64.rs`.

