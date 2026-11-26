# Context taint inspection, propagation and callback callers

Complete under ADR-130; implemented by `codex-context-taint-2026-11-26` under the user's continuation and
ADR-112 capability delivery policy.

Acceptance: taint symbolic ARM32, Thumb and AArch64 inputs, run a load/add/store
caller, inspect byte/register/expression membership, manually assign and union
taint through all six supported operand pairs, then clear destinations. Run
the same operations inside successful and failing concrete-read callbacks.
Observe exact native flags, errors, partial state and suppression on retry.

Deliver owner/scoped enumeration, operand/register/memory/range queries,
generic/address setters, assignment/union and tainted-expression queries.
Existing memory/register setters and taint-engine access use native checkTaint
guard errors; expression queries use checkSymbolic. Reuse the existing shared
TaintEngine, CPU and registry without a new production crate/dependency.
Public setters cover both taint and untaint through their boolean parameter.

Native matrix: three execution modes, four storage/pointer settings, four
input-taint seeds, five complete actions and three owner/callback routes.
Include unconfigured engines, alias parents, invalid immediate destinations,
wrapped byte addresses, empty queries and integer-token transport. Preserve
unordered membership by sorting only in the observer. Original recordings
are sealed before production changes. No tolerance, known difference,
activation or new solver/LLVM/DOT/lifecycle/release decision.

Impact: Context guards and taint front-facing methods, scoped callbacks,
symbolic expression flags and ARM consumers. During development run public
Context taint tests and the complete new corpus. Integration requires all
retained native/Rust corpora, affected Context/callback/taint/execution gates,
workspace fmt/check/Clippy/tests/debug/release, exact new diff/gate/four shadow
modes, a measured map and bridge-inclusive benchmark. Preserve existing
recordings, generated bindings and receipts, using before-images for shared
files. [Primary contracts](research/context-taint-contracts.md).
