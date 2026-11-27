# Complete DOT lifting (migration audit R02)

Status: complete. Joint R01–R03 source-bound
[acceptance](../migration-audit-r1-r3/validation.json) passes.

The authorized DOT module is delivered through the existing binding-free AST
and ARM Context cores. `DotLifter` exports ASTs and expression slices, preserving
reference links, separately displayed variable occurrences, sorted SSA legends,
instruction/disassembly clusters, special parameter labels and persistent state.
Context and callback-scoped AST/expression entrypoints share one configured
lifter; engine reinitialization creates a fresh lifter. Direct construction and
fresh free-function exports are also available. No production dependency,
original-language fallback, activation, tolerance or known-difference waiver is
introduced.

## Verification

- 1,139/1,139 native/Rust cases match; strict rust-anything gate passes 14/14.
- The native corpus repeats exactly twice. All four generated shadow modes
  replay 1,139 cases with zero mismatches.
- Six public Context tests cover scoped callers, engine reset, live metadata,
  persistent definitions/variables, slice membership and order, error priority,
  presentation preservation, shared-root metadata and independent ARM32 predicate
  allocations. The transport adds five assertions, alongside retained fixture tests.
- The corpus exercises all 55 native node kinds, all three representations,
  AST/expression call sequences, null arguments, retained SSA dependencies,
  AArch64/ARM32/Thumb producer programs and length-aware metadata containing
  quotes, newlines and NUL. A C++ observer bypasses the Python DOT binding's
  NUL truncation without changing the underlying native lifter.
- Shared-root probes include sparse IDs `0,8,16,24`, 72 and 300 expressions,
  reversed references and multiple shared roots. The Rust lifter reproduces the
  retained MSVC unordered-map bucket arbitration with its u64 FNV-1a hash,
  duplicate-ID assignment and 8/64/512/power-of-two growth. An independent
  compiled STL probe verifies full iteration order for 39 matrices through
  2,049 insertions and 4,096 buckets, including duplicate IDs and sparse u64 keys.
- The complete scenario/bridge benchmark measures native 570.049 us versus Rust
  260.520 us, 2.188x. It includes graph/program construction, repeated exports,
  structural observation, JSON and Python transport; it is not application-wide
  or isolated export speed.

The public DOT surface exposed one previously hidden ARM32 allocation difference:
the unconditional predicate reused one `bvtrue` node for both operands. Native
constructs two nodes. This now preserves their separate graph identities, with
the same predicate value and existing textual semantics.

## DOT identity comparison contract

Pointer values are process-local, so cross-process equivalence uses a bijection
between AST allocations independently observed by native/Rust
`childrenExtraction(root, true, false)`. Each distinct allocation receives `nN`
in that traversal order; sharing remains sharing. The native monotonically
allocated variable-display counters remain `vN` with their exact values. Only
DOT identifiers, cluster identifiers/member IDs, edge endpoints and the dotted
legend-root link are renamed. Numeric contents of labels are untouched.

Native definition/edge/cluster order follows allocation addresses. The observer
compares sorted whole records, retaining multiplicity; order between top-level
records, including boilerplate fields and the complete legend, is not part of
cross-process equivalence. Multiline legend, node-label and cluster
blocks are retained byte-for-byte after identifier replacement; SSA/disassembly
order inside the legend remains exact. Labels, metadata, styles, multiplicity,
reference identity and edges must match. This permits graph-statement order changes
while rejecting merged/distinct-node changes and reordered instruction legends.
The raw native text and independent allocation maps are retained separately in
`native-raw.jsonl` and fingerprinted by `native-replay.json`.

The initial successful 941-case corpus, receipts and complete original observer
are preserved in `before-canonical-block-repair`. Its original comparison split
multiline legend lines; the current observer strengthens comparison by keeping
those blocks intact. All 941 original cases still independently replay exactly
with that archived observer. New statement/NUL fixtures required length-aware
C++ observation. The resulting 1,013-case corpus is retained in
`before-shared-root-extension` and remains an exact byte prefix of the final
1,139 cases. No observed native result was replaced to conceal a Rust mismatch.
The initial runtime-path failure attempt is also archived separately and is
not counted as native behavior evidence.

## Boundaries and reproduction

Compatibility targets the retained Windows x64 MSVC native implementation.
Other C++ standard libraries may choose different shared-root metadata winners;
their container order is not established by this Windows milestone. Lifter
state safely retains old graph/expression handles; dangling native metadata
dereferences and allocator reuse after freed owners are outside safe equivalence.
Arbitrary invalid UTF-8 metadata remains the separate R10 boundary. Raw native
quotes/newlines are intentionally not escaped, so some source metadata can
produce invalid Graphviz text, matching native behavior.

The metadata-order compatibility helper uses a vector to reproduce native
bucket-list insertion and therefore takes quadratic work for very large SSA
slices. DOT differential fixtures reach 300 expressions; the independent
map-order proof reaches 2,049 keys. The measured scenario speed does not
establish large-slice scaling; optimizing this helper is separate follow-up work.

Run with the retained native Python runtime:

```powershell
& rust/context-lea-planning/native-build/venv/Scripts/python.exe rust/dot-unit/verify.py
cargo test -p ferriton-arm-context-core --test dot --locked --offline
```

`verify.py --phase native|checks|shadows|bench|seal` supports focused replay.
The SHA256 recording seal covers the reference source, inputs, cases, native
observer/source/runtime and the independent map-order proof. Historical source
pins and recordings remain unchanged. Joint workspace, retained-adapter and
backend validation are recorded by the R01–R03 integration verifier.

[Gate](../dot-fixtures/gate.json) |
[Diff](../dot-fixtures/diff.json) |
[Native replay](../dot-fixtures/native-replay.json) |
[Shadows](../dot-fixtures/shadows.json) |
[Benchmark](../dot-fixtures/bench.json) |
[Recording seal](../dot-fixtures/recording-seal.json) |
[Public tests](../arm-context-core/tests/dot.rs) |
[MSVC map proof](../dot-fixtures/native/map-order-validation.json).
