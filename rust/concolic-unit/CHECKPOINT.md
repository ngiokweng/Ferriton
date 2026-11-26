# Context concolic replay and path inspection

Context concolic replay and path inspection is complete under ADR-129 and
`codex-concolic-2026-11-26`. One capability includes 26 owner APIs and matching
scoped callback entry points: symbolic input updates, register/memory
reevaluation, expression/variable lookup and slicing, path queries and edits.
The binding-free example changes an input from 37 to 1 to 100 and obtains
symbolic results 42, 6 and 105 while the physical result remains 42.

All 1,111 new native cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All 74 retained native/Rust corpora freshly match
298,256 cases. Final rebuilt Rust replay matches 299,367 cases across
75 adapters, bound to final source and DLL hashes. Nine affected gates,
workspace fmt/check, warnings-denied Clippy, 1,232 tests and debug/release
builds pass. Eight public tests and 5,400 independent native integer/path
checks cover the acceptance scenarios. Production dependencies contain neither
Python nor the original Triton implementation.

Complete fixture timing is 794.584 us native versus 496.470 us Rust (1.60x), including program setup,
execution, repeated graph/path observations, JSON and the bridge. This does
not establish isolated API or application speed.

Input changes reevaluate retained ASTs and synchronize the input's original
physical location; they do not rerun the program or replace recorded taken
metadata. Callback failures preserve updated graph values before the physical
write and retain native callback suppression. Earlier recordings, source pins,
generated bindings and receipts remain intact. No tolerance, known difference
or source activation is introduced. Existing instruction-form, lifecycle,
duplicate-alias, solver/LLVM, DOT-equivalence and release-target boundaries
remain. Whole-library migration is incomplete; no capability is currently
claimed. Keep subsequent units capability-sized under ADR-112.

The implementation lives in `arm-context-core/src/concolic.rs` and reuses the
existing registry, AST, path and CPU services. A single generated PyO3 package
provides characterization transport; it is outside the production dependency
closure. Only local package/dependency entries are added to the lockfile.

The finite native corpus covers AArch64, ARM and Thumb, five boundary inputs,
three memory modes, four callback modes and five path/input actions, plus
generated invalid requests. It checks physical versus symbolic state,
ascending byte reads, expressions retained by instruction owners, SSA slices,
unique alias/name lookups, missing IDs, invalid ranges and input overflow.
Public tests also cover all 26 unconfigured-engine errors, copied path thread
and NUL-bearing comments, weak expression expiry, resymbolization and callback
reentry. Reevaluating symbolic output leaves physical output commits explicit.

The pinned Python binding omits native path range/thread overloads; a small
C++ observer calls them directly. Python's signed thread transport and NUL
comment truncation stay in the verification seam; public Rust retains native
u32 thread metadata and length-aware strings. An observer-only callback
extraction refreshes source provenance while preserving every initial expected
byte. The initial seal and before-images are retained. Native errors captured
as JSON are independently audited in the coverage receipt. Size accounting
uses the actual C++ Context/registry/path sources behind the Python seam;
no gate check is waived.

[Plan](../concolic-plan.md) |
[Contracts](../research/concolic-contracts.md) |
[Validation](../concolic-integration/validation.json) |
[Diff](../concolic-integration/diff.json) |
[Gate](../concolic-integration/gate.json) |
[Coverage](../concolic-integration/coverage.json) |
[Retained regression](../concolic-integration/retained.json) |
[Final Rust replay](../concolic-integration/final-rust-replay.json) |
[Affected gates](../concolic-integration/affected-gates.json) |
[Shadows](../concolic-integration/shadows.json) |
[Preservation](../concolic-integration/preservation.json) |
[Measured map](../concolic-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/concolic.rs) |
[Public example](../arm-context-core/examples/concolic_replay.rs).

Run the binding-free example:

```powershell
cargo run -p ferriton-arm-context-core --example concolic_replay --locked --offline
```

Reproduce the complete milestone with the retained CPython runtime:

```powershell
$concolicPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
& $concolicPython rust/concolic-unit/verify.py
```

The verifier supports isolated `--phase` runs. Recording scripts refuse to
replace seals. Original sources stay as reference.
