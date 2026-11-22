# Handoff

ADR-023 completes the bounded non-array statement/binding native planning
checkpoint after ADR-022. Claim `codex-ast-statement-plan-2026-11-21` is
complete; no unit is currently claimed. The production graph still supports
46 kinds through `ferriton-ast-foundation-core`; no new Rust implementation,
bridge, recording or whole-library cutover has occurred.

Start with [ast-statement-plan.md](ast-statement-plan.md),
[checkpoint](ast-statement-planning/README.md),
[validation](ast-statement-planning/validation.json),
[source research](research/ast-statement-operators.md), ADR-023 in
[DECISIONS.md](DECISIONS.md), [MAP.md](MAP.md) and [PORT_MAP.md](PORT_MAP.md).
The next proposed implementation unit is ASSERT, COMPOUND, DECLARE, FORALL,
LET and STRING in the same shared graph, completing 52 non-array kinds.
Review/approve this concrete plan before bridge/record/Rust edits.

Native evidence: 783 scenarios, 39,574 operations per run, ten exact executions
each across five paired sequential histories; no normalization. All ten
selected init validation errors and all three DECLARE printer throw sites are
observed, with 13 distinct messages. All scalar widths 1..512, three printers,
UTF-8/NUL/empty strings, byte hashes, contexts/modes, collections, aliases,
raw LET caches, references/copies/unroll/search, extra children, partial errors,
ancestor init and depth/hash boundaries are covered. Three whole unchanged
original representation/duplication methods run twice with 1,032 independent
native Python/C++ query checks. Solver/lifting methods are not claimed.

Critical rules: only FORALL is logical and it always evaluates to zero;
ASSERT/LET remain nonlogical, and LET does not substitute aliases. Metadata
width zero is defined for STRING/COMPOUND and can be copied by LET. STRING
hashes native bytes; init ignores attached children while generic copies can
register them. FORALL invalid-binder printing is undefined and guarded;
DECLARE invalid-sort printer errors are valid observations. Native Python
`duplicate()` unrolls references and is captured as the seam's `unroll`,
separate from C++ normal `duplicate`.

The proposed typed-core string contract follows native C++ length-aware
std::string/stream semantics for valid UTF-8, including embedded NUL and the
current Windows signed-char hash behavior. Eight independent Python/C++
string checks agree; two NUL fixtures explicitly record original Python
constructor truncation. That Python transport behavior is not the proposed
core contract. This distinction and defined zero-width metadata are included
in the pending implementation approval. Other platform/invalid-byte behavior
needs separate decisions.

All 7,741 retained graph cases match old/new native seams: foundation 879,
scalar 3,227, transforms 2,081 and predicates 1,554. All 609 prior artifacts
are retained: 605 exact at existing paths and four checkpoint documents
archived under `ast-statement-planning/before/rust/` before updates. All 39
source-lock and 15 native inventory hashes match; the original is clean at
its pin. Production/configuration/recordings/generated bindings and earlier
reports stay exact. The canonical map measures thirteen adapters: twelve
unchanged ports plus pending `ast_statement.py`, not a complete C++ inventory.

No new Rust gate/diff/benchmark result is claimed for native planning. The
prior implementation checkpoint remains at
[ast-predicate-integration/README.md](ast-predicate-integration/README.md):
five gates 12/12, exact new/retained diffs, 165 workspace tests, an independent
all-46-kind consumer and 20,000 mixed nodes on a 256 KiB stack. Historical
bridge samples are predicate 1.18x, transform 1.46x and scalar 0.83x;
typed-core performance remains unmeasured.

Load rust-anything on continuation. After approval, claim/bridge/record this
one six-kind unit and satisfy every completion check in the plan: extend only
the shared model, pass six new/retained gates/diffs, link a pure all-52-kind
consumer with 20,000 mixed nodes on 256 KiB, run all shadows/benchmark and
locked workspace/consumer/native/preservation checks, then stop. Arrays,
symbolic/path/taint engines, callbacks/Context, IR and ARM execution remain
open; solver/LLVM, additional platforms and cutover remain separate decisions.
