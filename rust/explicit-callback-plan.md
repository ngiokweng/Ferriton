# Explicit callback dispatch and lazy external inputs

Complete under ADR-136; implemented by `codex-explicit-callback-2026-11-26` under ADR-112 and ADR-136.
Complete the Context memory/register callback facade with owner/scoped APIs,
using the existing local callback traversal, suppression and LEA implementation.

Acceptance: an external event supplies register input 37 and memory operand 5
before a load/add/store program produces 42 on AArch64, ARM and Thumb. Direct
dispatch itself performs no physical read, validity check or concretization.
Characterize all five callback kinds with absent/unrelated/active callbacks,
unconfigured and detached owners, default operands, LEA refresh, same/cross-kind
reentry, callback failures, sticky suppression and copied-CPU donor separation.

Impact: explicit local memory/register dispatch and its scoped callers; existing
concrete callback, LEA, concrete-state and engine-lifecycle consumers. Production
reuses the binding-free Context with no new dependency. Development runs focused
public tests and the new native corpus. Integration runs affected gates, four
shadow modes, all retained native/Rust corpora, workspace fmt/check/Clippy/tests
and debug/release builds, a measured map and a bridge-inclusive benchmark.
Preserve historical source pins, recordings, generated bindings and receipts.
