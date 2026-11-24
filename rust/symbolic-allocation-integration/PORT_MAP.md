# Symbolic allocation implementation map

| Scope | Rust location | Recorded verification | Status |
| --- | --- | ---: | --- |
| Generic callback-aware volatile creation | `ferriton-arm-context-core::ArmContext::new_expression` | 325/325 adapter cases | Implemented; crate gate's LOC check remains open |
| Instruction volatile creation and live-ID attachment | `ferriton-arm-context-core::ArmContext::create_volatile_expression` | 325/325 adapter cases | Implemented; covered by the same scenarios |
| Registry ID staging | `ferriton-ast-foundation-core::SymbolicRegistry::{reserve_expression,publish_expression}` | 325/325 adapter cases | Implemented |
| Registry seed and implicit register/memory/array/aligned/concretization paths | Existing callback-free APIs | Not part of this unit | Retained for a later plan |

The bridge crate is `rust/symbolic-allocation-unit`, with `scenario` as its
single export. The bridge is verification infrastructure; no source binding is
enabled. See the [checkpoint](../symbolic-allocation-unit/IMPLEMENTATION_STATUS.md),
[audit](AUDIT.md) and [validation](validation.json).
