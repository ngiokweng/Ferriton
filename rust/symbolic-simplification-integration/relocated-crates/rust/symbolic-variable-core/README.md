# ferriton-symbolic-variable-core

Plain Rust target of the verified `symbolic-variable-unit/src/port.rs`. Exports
`SymbolicVariable` and `VariableKind` with no production dependencies or Python
verification code.

Constructor IDs/origins are explicit. Widths are 1..512; generated names, aliases
and comments remain independent, copies own their text and ordering compares IDs
only. UTF-8 aliases/comments include embedded NUL. Factory allocation and AST
shared ownership remain separate engine/graph contracts.

[ADR-014](../semantics-leaves-integration/README.md) verifies the unchanged 2,392-case
recording and a plain consumer shared with the numeric and modes targets.
