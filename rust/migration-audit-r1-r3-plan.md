# Migration audit R01–R03

Authorized by the user's 2026-11-27 request to continue R1–R3 in
[MIGRATION_AUDIT.md](MIGRATION_AUDIT.md), using rust-anything and the complete-module
rules in [RULES.md](RULES.md). Each row below is a complete delivery module.
No new registry dependency, architecture or release target is required.

Status: complete. The [integration checkpoint](migration-audit-r1-r3/CHECKPOINT.md)
and [acceptance receipt](migration-audit-r1-r3/validation.json) retain final
source/artifact pins, exact new diffs, historical replay and the separately
re-recorded current-native MOV results. Historical expectations remain unchanged.

| Module | Implementation contract | Evidence and acceptance |
| --- | --- | --- |
| R01: current AArch64 MOV | Insert the source element into the old destination parent after reading the source; retain other lanes and both symbolic dependencies; union destination/source taint. Keep whole-vector, register extraction, MOVK and extended ADD behavior. Cover owner/scoped instruction and block execution. | New current-sibling oracle with source/runtime seal, unchanged original eight-test regression, independent lane model, six callers, concrete/symbolic/taint matrices, exact diff, bench, four shadows and gate. Preserve the old pinned native library and its recordings. |
| R02: complete DOT lifting | Public direct stateful lifter and AST/expression entrypoints; SSA slice, reference edges, literal labels, variable identities, metadata/legend, accumulated graph state; owner/scoped Context calls and engine reset behavior. | Native direct allocation observer and independently assigned graph identities; retain labels, sharing, edge multiplicity/order policy and persistent state. Pointer addresses differ across processes; compare their graph identities without erasing sharing. Exact normalized observations, public consumers, bench, shadows and gate. |
| R03: public SMT converters | Feature-gated Triton→Z3, Z3→Triton and Triton→Bitwuzla APIs returning actual composable backend terms; native defaults, evaluation mode, persistent symbols/variables/sorts, reverse errors and ownership. | Direct native C++ converter observations and safe public Rust consumers; operator/width/evaluation/state/error cases, enabled/disabled feature matrix, exact diff, bench, shadows and gate. |

Production uses the existing binding-free AST, ARM Context and Solver crates.
Python scenario crates are proof transports. The retained source pin remains
unchanged; R01 adds a separately sealed current-sibling reference.

The integration checkpoint rebuilds retained adapters, replays their original
and Rust cases, gates affected adapters in isolated copies, checks preservation
of old evidence and dependency versions, and runs workspace fmt/check/Clippy,
tests, Debug/Release builds and the eight LLVM/Z3/Bitwuzla combinations.
New receipts live under [migration-audit-r1-r3](migration-audit-r1-r3/), separate
from historical milestones. Existing R04 and R06–R15 boundaries remain outside
this authorization.
