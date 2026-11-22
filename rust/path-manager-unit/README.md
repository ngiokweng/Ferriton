# PathManager verification facade

This generated PyO3 crate exposes the `path_manager.py` observation adapter.
Its `port.rs` delegates to `ast-foundation-unit/src/port.rs`, which contains
the shared PathManager model and is also compiled by the binding-free
`ferriton-ast-foundation-core` target.

The bridge replays 278 recorded cases and passes its 12-check gate. See the
[implementation checkpoint](../path-manager-integration/README.md) for the
native contract, retained-facade replays, shadow modes, benchmark and locked
workspace validation.

Rebuild and replay from the repository root:

```sh
rust-anything build rust/path-manager-unit
rust-anything diff rust/path-manager-unit
rust-anything gate rust/path-manager-unit
python rust/path-manager-unit/check_shadow.py
```
