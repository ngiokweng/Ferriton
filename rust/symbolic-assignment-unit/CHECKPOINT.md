# Context manual symbolic state assignment and ARM consumers

Context manual symbolic state assignment and ARM consumers are complete under
ADR-131 and `codex-symbolic-assignment-2026-11-26`. Owner/scoped APIs assign a
retained expression to a parent register or memory and inspect symbolic byte
membership. The binding-free ARM example injects input + 5 into both locations,
then executes a load/add/store program: input 37 produces 84.

All 7,561 new native cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All 76 retained native/Rust corpora freshly match
301,237 cases. The unchanged final build matches 308,798 cases across
77 adapters, bound to source, recording and DLL hashes before and after
replay. All 18 affected gates, workspace fmt/check, warnings-denied Clippy,
1,256 tests and debug/release builds pass. Fourteen public tests include
84 independent ARM integer workloads; the native audit adds 17,874 independent
integer/membership checks.

Complete fixture timing is 935.355 us native versus
355.271 us Rust (2.63x), including setup, assignments,
execution, snapshots, JSON and the bridge. This is not isolated API or application speed.

Memory assignment retains descending byte publication, live source-root
replacement, branch-selected array publication, raw physical synchronization,
native errors and partial state on callback failure. Immutable registers receive
metadata changes without a physical write. Assignment does not propagate taint.
The initial binding-error corpus remains an exact byte prefix; the complete
observer supplements it. Both native recordings were repeated twice.
An additional 219 independently recorded cases include eight exact native
SET-callback lifetime checks; every recording was repeated twice.

Production reuses the existing engines and contains neither Python nor the
original Triton implementation in its dependency closure. No new production
dependency, tolerance, known difference, source activation or historical gate
waiver is introduced. Whole-library migration remains incomplete. Existing
instruction-form, lifecycle/alias, solver/LLVM, DOT and release-target boundaries
remain. The capability claim is complete; no capability is currently claimed.
Keep subsequent work capability-sized under ADR-112.

Implementation: `arm-context-core/src/symbolic_assignment.rs` supplies four owner
APIs and four scoped delegates. Parent-register installation reuses the registry
and raw SET path; memory uses the callback-aware expression allocator and raw
physical writer. The shared registry's new installation seam captures the array
branch chosen before callbacks; the existing installation entry retains its
prior behavior. No CPU/registry/expression borrow spans a user callback.

Native finite coverage includes ARM32, Thumb and AArch64; scalar, aligned,
array and aligned/ONLY_ON_SYMBOLIZED settings; three values; six normal,
constant, alias, width-error and wrapping actions; eight callback settings;
owner/scoped entry. It captures live-root replacement, both mode-toggle
directions, failed AST allocation and register/memory writes, partial byte
publication and retained IDs. Public tests add immutable xzr, retry suppression,
captured physical SET values, wrapping membership and array-history semantics.
This does not prove arbitrary instruction forms or malformed native metadata.

The initial observer called an unavailable Python origin accessor. Its 3,671
expected results are preserved. A separate complete observer uses the actual
public origin accessor and a small C++ raw-range query omitted by the Python
binding. Its 3,671 cases supplement the initial corpus without changing any
expected byte. The verification transport also preserves the pinned Python
callback binding's retained returned AST owners; production ownership is unchanged.
The final 219-case lifetime observer establishes old SSA dependency expiry
inside SET callbacks, including folding and register/memory variants, without
retaining a Rust root-lookup temporary through the physical callback.

Historical map staging used hardlinks to production source. Production was
detached and the historical links restored from exact entry bytes before
validation. The preservation receipt checks historical recordings, generated
bindings, source pins and receipts; no historical receipt is resealed to claim
it validates the new work. Replay workers resume only when the full source,
recording and binary pin is unchanged, and the final pin is checked again.

[Plan](../symbolic-assignment-plan.md) |
[Primary contracts](../research/symbolic-assignment-contracts.md) |
[Validation](../symbolic-assignment-integration/validation.json) |
[Diff](../symbolic-assignment-integration/diff.json) |
[Gate](../symbolic-assignment-integration/gate.json) |
[Coverage](../symbolic-assignment-integration/coverage.json) |
[Retained regression](../symbolic-assignment-integration/retained.json) |
[Final replay](../symbolic-assignment-integration/final-rust-replay.json) |
[Affected gates](../symbolic-assignment-integration/affected-gates.json) |
[Shadows](../symbolic-assignment-integration/shadows.json) |
[Preservation](../symbolic-assignment-integration/preservation.json) |
[Measured map](../symbolic-assignment-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/symbolic_assignment.rs) |
[Public example](../arm-context-core/examples/symbolic_assignment.rs).

Run the binding-free example:

```powershell
cargo run -p ferriton-arm-context-core --example symbolic_assignment --locked --offline
```

Reproduce the milestone with the retained runtime:

```powershell
$assignmentPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
& $assignmentPython rust/symbolic-assignment-unit/verify.py
```

Use `--phase replays` to resume an interrupted native/Rust corpus run. Changes
to source, recordings or DLLs invalidate prior per-adapter receipts.
