# Symbolic allocation implementation audit

The implementation follows the approved public generic volatile-expression
and instruction-associated volatile-expression scope. Registry seeding and
implicit register, memory, array, aligned and concretization allocation remain
callback-free.

`audit.py` checks the ADR-066 planning baseline before-images and all 3,591
other frozen artifacts. It permits only the workspace manifest/lockfile and
the two production Rust files changed for this unit. The planning verifier's
full pre-implementation preservation phase still reports the expected
`Cargo.lock` digest change; its baseline has not been rewritten. Its native
phase was replayed independently: 72 scenarios repeated ten times produced
the same 720 observations, including 42 malformed transport cases.

The implementation bridge matches 325/325 cases. `check_shadow.py` replays all
cases through old, shadow, new and per-unit original-override modes with zero
mismatches. All 35 existing adapters were rebuilt and their 44,106 cases
replayed with zero mismatches. All nine related unit gates pass. The new
bridge's source-aware gate passes 12/12, counting both the Python facade and
the native C++ observer for the size check. This uses the project's audited
gate executable and its existing `size_sources` support; no check is disabled.
The complete result is recorded in [validation.json](validation.json).

Workspace format, locked offline all-target check, Clippy with warnings denied,
all 666 tests and the release build pass. The new bridge benchmark covers the
serialized test scenario, context creation, callbacks and JSON output; it does
not measure whole-application speed.

Reproduce the audits from the repository root with the retained Python 3.14.6
runtime. Run `audit.py` and `check_shadow.py` in separate processes. The gate
receipt comes from the project gate executable:

```powershell
rust/context-lea-integration/tool-target/debug/rust-anything.exe gate rust/symbolic-allocation-unit --json
```

No source activation or subsequent unit is included in this audit.
