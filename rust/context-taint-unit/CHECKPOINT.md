# Context taint inspection, propagation and callback callers

Context taint inspection, propagation and callback callers are complete under
ADR-130 and `codex-context-taint-2026-11-26`. Owner/scoped Context APIs expose
live byte/register/expression inspection, generic/address setters and all six
assignment/union operand pairs. Native taint-engine guard errors are preserved.
The binding-free ARM caller computes 42 and observes tainted output.

All 1,870 new native cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All 75 retained native/Rust corpora freshly match
299,367 cases. The unchanged final build matches 301,237 cases across
76 adapters, bound to source, recording and DLL hashes before and after
replay. Twelve affected gates, workspace fmt/check, warnings-denied Clippy,
1,241 tests and debug/release builds pass. Eight public tests include 36
independent ARM arithmetic callers and 96 byte-range checks; the native corpus
adds 4,182 independent expression/physical-state checks.

The complete observation fixture measures 558.107 us native versus
77.302 us Rust (7.22x), including setup, execution, queries,
JSON and the bridge. This does not establish isolated API or application speed.

Initial Python missing-method and invalid-kind errors remain recorded unchanged.
A separate C++ observer exposes the omitted generic query/set and raw-range
overloads; complete observations supplement the original corpus. Callback
failures retain taint mutations and native suppression. Production shares the
existing taint/symbolic/CPU owner; its dependency closure contains neither
Python nor the original Triton implementation. No tolerance, known difference,
source activation, production dependency or historical gate waiver is added.

Whole-library migration remains incomplete. Existing finite instruction-form,
lifecycle/alias, solver/LLVM, DOT-equivalence and release-target boundaries
remain. The capability claim is complete; no capability is currently claimed.
Keep subsequent migration work capability-sized under ADR-112.

Implementation: `arm-context-core/src/taint.rs` delegates to the existing
TaintEngine, SymbolicRegistry and owning CPU. Eleven new owner APIs and
matching scoped entry points complete the related inspection/propagation
surface; existing engine access and direct setters now use native checkTaint
guards. Tainted-expression enumeration checks the symbolic engine separately.
Unordered enumeration has no ordering promise. Plain setters change membership;
propagation can update live expression flags independently of membership.

The finite corpus covers AArch64, ARM and Thumb; four scalar/aligned/array/
pointer settings; four taint seeds; five actions; and direct, successful-callback
and failed-callback callers. It records all six propagation pairs, parent aliases,
wrapped byte updates, empty raw queries, unconfigured failures and transport
integer/duplicate-key rules. Public tests additionally verify base/index/segment
pointer queries on empty accesses, live overlap and unequal widths, exact C++
invalid-destination errors, immediate-union flags, retained expression handles
and weak expiry. The Python binding rejects invalid propagation destinations
before the C++ engine; this distinction remains in the characterization seam.

The initial 935 cases remain an exact prefix; 935 independently recorded complete
cases supplement them. Each native recording was replayed twice. Initial
reference/provenance/observer before-images and seals remain available. Caught
callback scaffolding was extracted without changing any expected byte, and its
errors are explicitly covered by the native audit and public tests.

The replay runner saves a receipt per adapter and resumes only when the source,
recording and binary pin is identical. Native/Rust integration and final replay
use one unchanged build; a before/after pin check binds all results to it.
Historical receipts and generated bindings remain unchanged. The current
verification package is outside the production dependency closure.

[Plan](../context-taint-plan.md) |
[Contracts](../research/context-taint-contracts.md) |
[Validation](../context-taint-integration/validation.json) |
[Diff](../context-taint-integration/diff.json) |
[Gate](../context-taint-integration/gate.json) |
[Coverage](../context-taint-integration/coverage.json) |
[Retained regression](../context-taint-integration/retained.json) |
[Final replay](../context-taint-integration/final-rust-replay.json) |
[Affected gates](../context-taint-integration/affected-gates.json) |
[Shadows](../context-taint-integration/shadows.json) |
[Preservation](../context-taint-integration/preservation.json) |
[Measured map](../context-taint-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/context_taint.rs) |
[Public example](../arm-context-core/examples/taint_flow.rs).

Run the binding-free example:

```powershell
cargo run -p ferriton-arm-context-core --example taint_flow --locked --offline
```

Reproduce the milestone with the retained CPython runtime:

```powershell
$taintPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
& $taintPython rust/context-taint-unit/verify.py
```

Use `--phase replays` to resume an interrupted full corpus run. A changed source,
recording or DLL invalidates prior per-adapter receipts automatically.
