# Comparison, logical and ITE implementation checkpoint

ADR-022 implements the sixteen comparison/logical/ITE kinds proposed by
[ADR-021](../ast-predicate-plan.md). The shared graph now supports **46 kinds**.
Production callers use `ferriton-ast-foundation-core`; the new PyO3 facade
`ferriton-ast-predicate` imports the same `ast-foundation-unit/src/port.rs`.
Generated bindings remain tool-owned, with no additional registry dependency.

The typed surface adds `ComparisonOp`, `LogicalOp`, all eight signed/unsigned
factories, `equal`, `distinct`, `iff`, `ite`, `lnot`, binary/collection
`land`/`lor`/`lxor`, and public `search`/`extract_nodes`. It preserves logical
versus one-bit-BV types, receiver/operand contexts, raw u512 comparisons,
selected-branch ITE symbolization, mode-dependent validation bypass, partial
mutation/error caches, references, hashes and all three exact printers.

| Unit | Exact recorded diff | Gate |
| --- | ---: | ---: |
| New predicates/logical/ITE | 1,554/1,554 | 12/12 |
| Retained foundation | 879/879 | 12/12 |
| Retained scalar bitvectors | 3,227/3,227 | 12/12 |
| Retained transforms | 2,081/2,081 | 12/12 |
| Retained numeric values | 3,409/3,409 | 12/12 |

The foundation gate scans the actual shared source: **5,042 Rust code lines**
against 4,907 configured native lines across AST/context, expression/memory,
the collection-template header and all three printers. The predicate facade's
six-line size check is not the production-size evidence. No tolerance,
normalization or known behavioral difference is used.

The initial 1,552 cases were recorded before production edits. Two supplemental
native copy/reference scenarios were subsequently recorded, preserving that
initial recording as an exact byte prefix. Original `shallowCopy` copies a
reference's caches without registering its expression root; its copied
ancestors can consequently retain stale values until explicit initialization.
The port preserves this behavior. See [supplement.py](supplement.py), its exact
native observations, and [recording preservation](recording-preservation.json).

The standalone [consumer](consumer/src/main.rs) links all 46 kinds, searches
new kinds, uses logical references, mutable expressions and actual MemoryAccess
LEA handles, and exercises modes, identity, variable updates and copy/unroll
behavior. Its normal dependency closure excludes Python, the original runtime
and JSON transport. Both tests and locked fmt/clippy/release checks pass. In
an empty directory, its release subprocess also constructs 20,000 mixed
predicate/logical/ITE/scalar/transform/reference nodes on a 256 KiB stack and
checks iterative rendering, traversal, search, copying, unrolling and release.

All old/shadow/new/kill-switch replays match **1,554/1,554**; shadow performs
1,554 comparisons with zero mismatches. Locked workspace formatting, clippy
with warnings denied, **165 tests** and release build pass. Eight new focused
shared-model tests cover raw signed caches, modes/context/identity, late errors,
selected-branch symbolization, reference suppression/recovery, hashes,
printers and copied-reference snapshots.

The measured bridge workload takes 2,707,100 ns/scenario for the original and
2,288,733 ns/scenario for Rust: **1.18x**. JSON/PyO3 transport is included;
typed-core performance is unmeasured. Historical scalar 0.83x and transform
1.46x results refer to different workloads and remain unchanged.

The [verifier](verify.py) replays the 1,341 native planning scenarios ten times
each over five complete paired allocation histories: 174,142 operations per
run, 37 messages and all 35 reachable selected initialization errors. It also
reruns three unchanged original methods with 180 independent Python/C++ query
checks, both supplemental scenarios twice, and all 6,187 prior native graph
cases through their retained seams. It audits the clean pinned original, all
39 source-lock hashes, 15 native inventory hashes, unchanged planning artifacts,
prior recordings/generated bindings and baseline artifacts. Detailed counts,
hashes and deliberate checkpoint changes are in [validation.json](validation.json).

Reproduce from the Ferriton root with the existing native oracle and sibling
patched rust-anything executable:

```powershell
python rust/ast-predicate-integration/verify.py --run-checks
```

Without `--run-checks`, the verifier validates saved Rust reports, replays the
native evidence, audits preservation, runs the release consumer and refreshes
the canonical map. `rust/PORT_MAP.md` measures twelve current characterization
adapters, all implemented with no changed originals. This does not represent
completed instruction execution or whole-library cutover.

The [approved plan](../ast-predicate-plan.md) is preserved as historical evidence.
Other graph families, engines, callbacks/Context, instruction effects, IR and
ARM execution remain open. Existing positive-width/acyclic/normal-allocation
and parent-order exclusions remain in force; solver/LLVM capabilities and
additional release targets require separate decisions. Stop at this unit's
implementation checkpoint before preparing another family's plan.
