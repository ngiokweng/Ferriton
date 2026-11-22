# Handoff

ADR-039 is complete (2026-11-22), claim
`codex-symbolic-address-2026-11-22`. The implementation checkpoint is
[symbolic-address-integration/README.md](symbolic-address-integration/README.md),
with command results in [validation.json](symbolic-address-integration/validation.json).
The new adapter matches 219/219 cases; all 20 retained adapters match
30,221/30,221 cases; eighteen gates pass 12/12; and all four shadow modes
replay 219/219 with zero mismatches.

The shared registry now constructs direct ARM32/AArch64 LEA ASTs from
base/index/scale/displacement, retains the optional `MemoryAccess` LEA node,
sets the concrete address from its initial evaluation, and uses that node for
fixed-address `MEMORY_ARRAY` reads. Later symbolic register updates change the
retained LEA value and concrete parent register state; they do not implicitly
recalculate the stored numeric address. `SYMBOLIZE_LOAD` controls whether the
array index remains symbolic. The typed ARM32/AArch64 tests pass;
the bridge benchmark is about 14,637 ns native versus 6,472 ns Rust per case
(2.26x, including observation transport).

The implementation boundary excludes decoder-specific decorators, segment or
PC-relative addressing, symbolic stores, writeback, implicit instruction
effects, `ONLY_ON_SYMBOLIZED`, instruction dispatch, engine copy/removal, area
overloads, taint and callbacks. Load the rust-anything skill before starting a
later unit; do not infer whole-library equivalence from this checkpoint.

ADR-038 completed the user-approved fixed-address `MEMORY_ARRAY` unit
(2026-11-22), claim `codex-symbolic-array-memory-2026-11-22`.
[Implementation checkpoint](symbolic-array-memory-integration/README.md)
and [validation](symbolic-array-memory-integration/validation.json) are the
current result. Stop here and wait before the next unit; reload the
rust-anything skill before a later unit; ADR-039 is the current implementation
checkpoint and no following unit has started.

The ADR-038 facade matches 377/377 recorded cases. Its twenty retained Rust
adapters were rebuilt and match 30,221/30,221 cases. Seventeen directly affected
gates pass all twelve checks. Four shadow modes replay 377 cases each, with
zero mismatches. Locked workspace fmt/check/clippy/tests/release pass, including
549 workspace tests and twelve isolated core tests. The standalone consumer
passes two tests and both real CPU targets' over-20,000-level STORE/REFERENCE
histories, retained reads, traversal, unrolling, printers and release on 256 KiB.
The bridge benchmark measures 421.73 us native versus 320.85 us Rust per case,
1.31x; no typed-core or ARM execution speedup is inferred.

The shared registry owns the lazy array and reuses both CPUs' concrete storage.
`MemoryState` now requires `gpr_bit_size()`. Memory AST/value reads need mutable
registry access; concretization receives the actual CPU and returns `Result`.
Area writes return `Result` too. All old call sites are adapted. Preserve the
32-bit ARM32 indexes versus u64 addresses/origins, retained snapshots, live
variable/concrete/array divergence, stale aligned owners and mixed-mode errors.
CONCAT's array rejection and Pcode's `Memory` reference label are also fixed.

Use the source-built tool fingerprint in `symbolic-array-memory-integration/tool.json`
for retained native `size_sources` gates. The stock CLI failure is preserved;
no check is waived. The AST core has no Python/JSON/oracle dependency. The CPU
cores retain their preexisting JSON decoder and Capstone dependencies; the
standalone memory caller uses neither JSON observations nor an oracle.

The historical [ADR-037 native evidence](symbolic-array-memory-planning/README.md)
and all old recordings/generated files remain unchanged. Its verifier checks
a pre-implementation baseline and will reject the authorized production delta;
use `symbolic-array-memory-integration/verify.py` for the current checkpoint.
The new baseline/ZIP and approved patch preserve the before/after audit.
ADR-039 now covers direct effective-address construction and symbolic array
indexes; symbolic-index instruction effects, memory copy/removal, remaining
native area overloads, taint and callbacks stay open.

ADR-036 completes the approved ARM32 and AArch64 byte-backed symbolic memory
unit and its `ALIGNED_MEMORY` cache. The binding-free AST core uses both CPUs'
existing concrete storage through `MemoryState`. The new PyO3 adapter matches
444/444 recorded cases and passes the 12-check gate. All four shadow modes
match. Fifteen retained adapters match all 17,454 cases and the locked
workspace checks pass. The adapter map now shows 20 of 20 recorded units ported.
[Implementation checkpoint](symbolic-memory-unit/README.md)
· [Validation](symbolic-memory-unit/validation.json)
· [Adapter map](PORT_MAP.md)

The approved byte-memory boundary and native planning evidence are recorded
under ADR-035.
[Plan](symbolic-memory-plan.md)
· [Native validation](symbolic-memory-planning/validation.json)

ADR-034 completes the approved ARM32/AArch64 SymbolicEngine register-state
unit on the shared AST (2026-11-22). The registry now owns the symbolic parent
register table, alias projection, register AST construction, symbolization,
assignment metadata, concrete synchronization and concretization.

The `symbolic-register-unit` adapter passes 217/217 recorded cases and its
12/12 gate. Shadow replay passes in all four modes with zero mismatches; the
bridge benchmark is 3.03x. The binding-free consumer exercises AArch64 scalar
and vector aliases plus ARM32 state. The existing AST foundation adapter still
matches 879/879 cases. [Implementation checkpoint](symbolic-register-unit/README.md)
· [Validation](symbolic-register-unit/validation.json)
· [Adapter map](PORT_MAP.md)

Workspace check, Clippy with warnings denied, tests, and release build pass after
isolating the CPU-backed register observer feature.

[Project map](MAP.md) · [Decisions](DECISIONS.md)
