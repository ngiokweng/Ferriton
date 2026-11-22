# ARRAY/SELECT/STORE implementation checkpoint

ADR-025 completes the approved ARRAY/SELECT/STORE extension on the single
shared AST graph in `ast-foundation-unit/src/port.rs`. The new
`ast-array-unit` crate is a verification facade over that model. Production
Rust consumers reach the same implementation through the binding-free
`ferriton-ast-foundation-core` target.

The graph now exposes ARRAY, SELECT and STORE node types and factories,
full-`u32` index-size metadata, sparse byte reads/writes, copied STORE
snapshots, low-64-bit address lookup, array-aware declarations and all three
native printer forms. Memory contents do not enter AST hashes; direct writes
do not refresh existing AST caches. SELECT and STORE preserve the distinct
validation order of concrete-index and explicit-index-node factories.

The array unit passes gate 12/12 and exact diff 166/166. Its bridge-inclusive
benchmark measured 117,516 ns per original call and 66,039 ns per Rust call
(1.78x). The generated shadow replay matched all 166 cases with zero
mismatches; old, shadow and new modes each replayed 166/166. Two focused model
tests cover sparse memory/hash independence, full-width indexes, address
truncation and snapshot isolation.

The binding-free consumer now tests public ARRAY/SELECT/STORE APIs and snapshot
semantics; all seven consumer tests pass, and locked consumer clippy and release
build pass. Workspace formatting, locked workspace tests and
`cargo check --workspace --locked` pass. Exact retained diffs also pass:
foundation 879/879, bitvector 3,227/3,227, transform 2,081/2,081, predicate
1,554/1,554, statement 994/994 and numeric 3,409/3,409.

Retained foundation and numeric rust-anything gates pass their formatting,
clippy, tests, safety, error, build, API and behavior checks. The current gate
also reports its size check for those two pre-existing implementation crates:
foundation counts the shared AST source against the 31-line Python adapter,
and numeric counts its 433-line Rust implementation against a 54-line adapter.
All other retained AST facade gates pass. No implementation was shortened or
behavior changed to satisfy these adapter-size ratios.

The existing external consumer has no PyO3 dependency in its normal graph.
Locked workspace check, workspace tests, formatting, consumer clippy and
release build pass. The core's graph remains finite/acyclic and normal
allocation only; solver conversion, symbolic memory/execution engines, LLVM,
callbacks, IR and ARM execution were not added. No known differences or
tolerances were introduced.

See the approved [plan](../ast-array-plan.md), native
[validation](../ast-array-planning/validation.json), and the implementation
details in [DECISIONS.md](../DECISIONS.md#adr-025-implement-arrayselectstore-in-the-shared-graph).
Stop at this unit checkpoint before selecting further work.
