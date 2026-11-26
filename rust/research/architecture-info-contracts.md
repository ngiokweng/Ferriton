# ARM architecture metadata and NOP contracts

Primary source: Triton revision `0ff0315021c416995e169334b25eb84f818caaeb`,
retained in `rust/oracle-native/triton-pinned`.

- [Context facade](../oracle-native/triton-pinned/src/libtriton/context/context.cpp:231)
  forwards predicates, sizes, parent lookup, endian and NOP to Architecture.
  Only inventory methods check Context architecture first. Unconfigured flag,
  register and validity predicates return false; register count and GPR sizes
  return zero. Endian, parent and NOP queries throw Architecture errors.
- [Architecture](../oracle-native/triton-pinned/src/libtriton/arch/architecture.cpp:89)
  classifies Register values by ID alone. Parent-by-value uses the supplied parent
  ID; parent-by-ID first resolves canonical register metadata. Never replace the
  value overload with canonicalization of its ID.
- [AArch64 classification](../oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp:235)
  distinguishes its four flags from GPR/scalar/vector/system registers.
  [ARM32](../oracle-native/triton-pinned/src/libtriton/arch/arm/arm32/arm32Cpu.cpp:145)
  recognizes its GPR/APSR range and four separate flags. Both CPUs report
  `ID_REG_LAST_ITEM`, the global enum limit, rather than inventory length.
- [NOP selection](../oracle-native/triton-pinned/src/libtriton/arch/architecture.cpp:389)
  returns a copy of a raw Instruction constant for the current architecture and
  current Thumb state. It does not disassemble, execute or attach symbolic state.
  [Instruction constructor](../oracle-native/triton-pinned/src/libtriton/arch/instruction.cpp:30)
  supplies default metadata. The factory must leave decoder IT state intact.
  The raw constants are precisely byte-array Instruction constructors:
  [AArch64](../oracle-native/triton-pinned/src/libtriton/includes/triton/aarch64Specifications.hpp:87),
  [ARM and Thumb](../oracle-native/triton-pinned/src/libtriton/includes/triton/arm32Specifications.hpp:81).
  The observer returns the factory's bytes and reconstructs that same public
  constructor through Python, whose binding exposes the rest of the observations.
- Native all-register maps and parent-pointer sets have allocation-dependent
  iteration order; existing CPU/value observations compare membership sorted by
  ID. This capability uses the same boundary, and provides owned Rust snapshots.
  [CPU inventories](../oracle-native/triton-pinned/src/libtriton/arch/arm/aarch64/aarch64Cpu.cpp)
  and the previously verified CPU metadata are reused, not reconstructed tables.

No new dependencies or high-risk external library choices are needed. Native
Python bindings omit NOP and numeric-ID predicate overloads; a separate C++
observer calls those exact methods without editing Triton or its binding.

The finite callback corpus inspects metadata and executes NOPs on the live owner.
Architecture replacement occurs at direct entry only: replacing a suspended
CPU's owner can destroy the native receiver and is excluded by the existing
lifecycle boundary. This is not an accepted difference or a promise of arbitrary
native callback/CPU lifetime equivalence.
