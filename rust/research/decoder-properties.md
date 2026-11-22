# Shared property integration in CPU decoders

Primary sources are the unchanged pinned sibling Triton checkout (`0ff0315021c416995e169334b25eb84f818caaeb`) and the existing local Capstone binding. No new external crate is needed: both decoders consume the already verified workspace `ferriton-arm-operands` type.

- `aarch64Cpu.cpp:459-460,490-496,517-530,563-564`: immediate/FP shifts, memory-index shifts/extensions, and register shifts/extensions/VAS/vector-index are distinct operations. Register extension destinations use the preceding operand's size; memory-index destinations use the base register's bit size. System-register operands retain default properties.
- `arm32Cpu.cpp:350-355,375-411,458-494`: immediate subtraction is independent of its value. Immediate shifts and register shifts occupy separate storage. RRX is forced to an immediate shift of 1. RRX_REG is rejected with the original decoder error. Memory-index subtraction belongs to the index register.
- `register.cpp:73-78`: a VAS suffix is appended only for a nonzero VAS ID; vector index does not change this register name. Preserve the current transport shape, which does not expose vector index.
- `armOperandProperties.cpp:159-191`: reuse the shared extension setter, including validation order and mutation before failure. Decoder-local properties are discarded on failure; expose the same error text through the existing scenario envelope.
- `rust/vendor/capstone/src/arch/arm64.rs:276-283`: the safe binding represents the original signed vector index as `Option<u32>`; `None` corresponds to -1.

The existing AArch64 and ARM32 corpora remain the behavior baseline. Add focused Rust tests for conversion boundaries and replay the entire AArch64 corpus in a Rust test, as ARM32 already does. Native ARM32 recordings additionally verify subtraction and PC-relative fields missing from the Python wrapper. The finite corpus and Capstone 5.0.6/5.0.7 version difference remain limits of decoder coverage.
