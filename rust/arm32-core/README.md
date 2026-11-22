# ferriton-arm32-core

Plain Rust library target for the verified `Arm32Cpu` and its existing `Register`
type. The library path points directly to
[the implementation](../arm32-unit/src/port.rs), excluding the generated Python
module entry point. Its dependencies contain no PyO3 or original Triton runtime;
the existing Capstone C dependency and JSON disassembly/scenario API remain.

```rust
use ferriton_arm32_core::Arm32Cpu;

let mut cpu = Arm32Cpu::new();
cpu.set_thumb(true);
assert!(cpu.is_thumb());
```

Existing implementation unit tests run in `arm32-unit`. The
[dual-CPU consumer tests](../aarch64-core/tests/both_cpus.rs) link this library
alongside `ferriton-aarch64-core`, including native fields absent from the Python
wrapper. This target introduces no common Register facade or instruction
execution API. See the [ADR-009 checkpoint](../cpu-integration/README.md).
