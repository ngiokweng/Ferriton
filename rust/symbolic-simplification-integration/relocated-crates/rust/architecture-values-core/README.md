# Binding-free architecture values

`ferriton-architecture-values-core` compiles the existing verified
`architecture-values-unit/src/port.rs` directly. It exposes `BitsVector`,
`RegisterId`, `Register`, `RegisterSource`, `RegisterState`, `MemoryState`,
`Immediate` and `Endianness` at its crate root. Value methods have one source implementation. The unit package's
default `verification` feature enables its Python parser, scenario runner and
private CPU resolver; this production target does not define that feature.

Direct dependencies are `ferriton-arm-operands-core` and `num-bigint`. Its full
dependency closure contains no Python, verification bridge, CPU or Capstone.
Both CPU targets depend on this value target and implement `RegisterSource` and
`RegisterState`, so consumers can construct shared metadata and pass a CPU as
callback-free concrete state without a crate cycle:

```rust
use ferriton_aarch64_core::Aarch64Cpu;
use ferriton_architecture_values_core::{Register, RegisterId};

let cpu = Aarch64Cpu::new();
let id = RegisterId(cpu.register("x0")?.id());
let metadata: Register = Register::from_cpu(&cpu, id)?;
assert_eq!(metadata.get_bit_size(), 64);
```

`Register::from_cpu(INVALID)` returns the native default without lookup. Direct
`RegisterSource::get_register(INVALID)` returns the CPU's native lookup error.
`RegisterState` provides the global register-table size plus callback-free
concrete reads and writes by `RegisterId`; its implementations share the CPU's
existing storage. Register metadata itself remains independent copied data.
Decoder output and AST-backed operands remain separate APIs.

`MemoryState` provides callback-free scalar and byte-area operations over each
CPU's existing little-endian memory. Addresses wrap at 64 bits on both targets.
The symbolic engine uses this trait to read concrete bytes and synchronize
writes without dispatching callbacks.

See the [ADR-011 checkpoint](../value-integration/README.md) for native snapshots,
gates, dependency audit and the release consumer.
