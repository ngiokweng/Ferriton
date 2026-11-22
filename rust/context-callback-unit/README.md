# ARM Context and direct concrete callbacks

`ferriton-arm-context-core` provides an `ArmContext` for ARM32 and AArch64
without Python bindings. It owns either existing CPU core and shares modes
with the AST context, symbolic registry and taint engine. Architecture clear
clears the physical state. Reset also replaces the AST and engines and clears
callbacks and modes. Architecture selection retains callbacks and modes.
[Rust API](../arm-context-core/src/lib.rs)

Register the four typed callback kinds with caller-chosen identities.
Registration preserves order and removal deletes the first match. The
callback view supports nested concrete access to the same Context. Reentry
suppresses the active kind, and an error leaves that kind suppressed across
lifecycle changes.

Area writes finish the physical pass before synchronizing symbols. A write
callback error leaves the physical prefix committed with its symbols intact.
In `MEMORY_ARRAY` mode the sync pass dispatches byte reads even when write
callbacks are disabled. A read callback error leaves the physical write and
the completed symbolic sync prefix committed.
[Native contract](../context-callback-plan.md)

The bridge matches 453 recorded cases, including 242 frozen observations.
The pinned gate passes all 12 checks. Each of the four shadow modes matches
all 453 calls. All 28 retained adapters match 33,124 cases in native and
rebuilt Rust replay. The locked workspace checks pass, including 600 tests
and the release build. Three binding-free tests use both CPU cores.

The bridge benchmark averages 129.13 µs native and 7.66 µs Rust per recorded
call, a 16.86× speedup. The measurement includes Python, JSON and the
observer fixture.
[Validation](validation.json)

Run the verifier below from the Ferriton root with the native observer and
the source-built `rust-anything` executable available. It rebuilds and replays
the 28 retained adapters, verifies frozen artifacts, runs the locked workspace
checks and measures the bridge benchmark. The verifier for ADR-052 remains
the historical preimplementation checkpoint.
[Native observer build](../context-callback-planning/README.md)

```powershell
python rust/context-callback-unit/verify.py
```
