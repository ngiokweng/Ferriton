# ferriton-modes-core

Plain Rust target of the verified `modes-unit/src/port.rs`. Exports `Mode` and
`Modes` with no production dependencies or Python verification code.

`Modes::new()` enables only PC_TRACKING_SYMBOLIC. `clear_modes()` clears all flags,
including that constructor default. Clone and assignment have independent value
semantics. Mode-dependent AST/engine effects remain later work.

[ADR-014](../semantics-leaves-integration/README.md) verifies the unchanged 4,707-case
recording, every flag subset and a plain consumer shared with the other leaves.
