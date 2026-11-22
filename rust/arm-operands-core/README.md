# ferriton-arm-operands-core

Plain Rust library target for the shared, verified `ArmOperandProperties` implementation. Both CPU decoders depend on this package.

```rust
use ferriton_arm_operands_core::ArmOperandProperties;

let mut properties = ArmOperandProperties::new();
properties.set_shift_immediate(3);
assert_eq!(properties.get_shift_immediate(), 3);
```

The library target points directly to [`../arm-operands-unit/src/port.rs`](../arm-operands-unit/src/port.rs). There is one property implementation; the existing unit crate compiles the same file with its generated Python bindings and runs its tests. This target omits those bindings so dependent CPU bridges do not link a second `PyInit__native` entry point. It adds no Python dependency. The temporary scenario transport and its existing serde_json dependency remain in the shared source until the eventual bridge-removal checkpoint.

See [ADR-004](../DECISIONS.md) and [decoder integration research](../research/decoder-properties.md).
