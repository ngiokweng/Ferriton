# Statement and binding AST verification bridge

Completed under ADR-024. This PyO3 characterization facade calls the single
shared graph in `../ast-foundation-unit/src/port.rs`. Production Rust callers
use `ferriton-ast-foundation-core`, which exposes all 52 non-array kinds without
Python or JSON dependencies.

All 994 cases were recorded before Rust edits and match the pinned native
oracle exactly. Gate passes all 12 checks; old/shadow/new/kill-switch modes
have zero mismatches. Native and preservation evidence, retained gates, locked
workspace/consumer checks and the bridge benchmark are in the
[integration checkpoint](../ast-statement-integration/README.md).

Generated bindings are tool-owned. The facade's size check does not measure
the shared production source; the foundation gate performs that check.
ARRAY/SELECT/STORE, engines and ARM execution remain later work.
