# ferriton-ast-transform

Verification-only PyO3 facade for the seven bitvector transform kinds added by
ADR-020: BSWAP, BVROL, BVROR, CONCAT, EXTRACT, SX and ZX. `src/port.rs` imports
the single shared implementation in `ast-foundation-unit/src/port.rs`.
Production callers use `ferriton-ast-foundation-core` and do not link PyO3.

The generated `scenario(str) -> str` bridge passes exact diff **2,081/2,081** and
gate **12/12**. All old/shadow/new/kill-switch corpus replays agree, with zero
shadow mismatches. No generated binding was hand-edited.

The [implementation checkpoint](../ast-transform-integration/README.md) contains
the new and retained gates/diffs, timing sample, native audits, preservation
accounting, standalone consumer and reproduction instructions. The measured
bridge speedup is 1.46x; direct typed-core performance is unmeasured.

The finite acyclic positive-width domain, wrapped-positive u32 extensions and
deferred cases are recorded in the [approved plan](../ast-transform-plan.md).
This is a bounded graph extension, not completed instruction execution or
whole-library cutover.
