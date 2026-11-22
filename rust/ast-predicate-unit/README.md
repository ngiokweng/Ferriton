# ferriton-ast-predicate

Verification-only PyO3 facade for the sixteen comparison/logical/ITE kinds
implemented under ADR-022. `src/port.rs` imports the single shared production
model in `ast-foundation-unit/src/port.rs`; production callers use the
binding-free `ferriton-ast-foundation-core` target.

The generated `scenario(str) -> str` bridge passes exact diff **1,554/1,554**
and gate **12/12**. The initial 1,552 cases remain an exact byte prefix after
two native copy/reference scenarios were added. All old/shadow/new/kill-switch
corpus replays agree, with zero shadow mismatches. Generated bindings are
unchanged, with no known difference or numeric tolerance.

The [implementation checkpoint](../ast-predicate-integration/README.md) contains
new/retained gates and diffs, native and preservation audits, the standalone
46-kind consumer, deep small-stack verification and reproduction instructions.
The measured JSON/PyO3 bridge speedup is **1.18x**; typed-core performance is
unmeasured. The [approved plan](../ast-predicate-plan.md) retains the bounded
domain, ITE validation-bypass behavior and deferred cases.
