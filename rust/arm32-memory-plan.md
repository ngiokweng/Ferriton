# F4j: ARM32/Thumb packet memory and exclusive updates

Complete under ADR-125; claim `codex-f4j-2026-11-25`, authorized by the user's continuation under ADR-112.
AArch64's 175 native dispatch IDs already have Rust routes (ADR-124); their
finite recorded-form limits remain unchanged.

Deliver LDRB/LDRH/LDRSB/LDRSH, STRB/STRH, LDRD/STRD and LDREX/STREX
through the existing six owner/scoped instruction/block and prepared routes.
Acceptance programs decode signed packet fields, store narrow results, copy
pairs, and perform successful/failed/repeated exclusive word updates. Include
ARM predicates and Thumb IT, symbolic memory, taint, writeback, callbacks,
replacement roots and partial failures. Reuse existing LDR/STR and engines.

Read the pinned arm32Semantics.cpp narrow loads at 2024/2128/2232/2473,
pair accesses at 2336/4328, exclusives at 2434/4437 and stores at 4254/4480.
Preserve AST/read/publication order, the LDRSH pre-index comment quirk,
pair fixed-address accesses, LDRD's second execution-state input, unconditional
exclusive-tag updates, and failed STREX memory publication/taint. Hardware
atomicity, other exclusive sizes and unhandled encodings are not promised.

Record and repeat the native corpus before dispatch changes. Keep all retained
recordings, bindings and receipts, saving before-images of changed shared files.
Develop with focused differential and public Rust tests. At delivery run the
new gate/diff/four shadows/bridge benchmark, all retained native/Rust corpora,
affected execution gates, workspace fmt/check/Clippy/tests and debug/release
builds, preservation and measured map. No new production crate/dependency,
unsafe, tolerance, activation or behavior difference is authorized.

LDM/STM/STMIB/PUSH/POP, ADR, TBB/TBH, PKHBT/PKHTB, SMLABB/SMLABT/SMLATB/SMLATT
and UMAAL remain for subsequent capabilities;
solver/LLVM, lifecycle aliases and release-target decisions remain unchanged.
