# Bitvector transform implementation checkpoint

ADR-020 completes BSWAP, BVROL, BVROR, CONCAT, EXTRACT, SX and ZX in the
existing shared graph. The supported graph now has 30 kinds. Production
callers use `ferriton-ast-foundation-core`; the new `ferriton-ast-transform`
PyO3 crate is a verification facade over that same source, with generated
bindings left tool-owned.

The public factories are `AstContext::{bswap,bvrol,bvror,bvrol_node,bvror_node,
concat,concat_many,extract,sx,zx}`. Integer-count rotation and AST-count rotation
remain distinct. Binary concat inherits the first operand's context; collection
concat uses the receiver's context and preserves singleton identity. Factories,
reference-aware simplifiers, all three printers, hashes/parents/depth, raw u512
caches and committed error states follow the pinned native observations.
Native u32-wrapped extension widths with positive results are supported.

| Unit | Exact recorded diff | Gate |
| --- | ---: | ---: |
| New transforms | 2,081/2,081 | 12/12 |
| Retained foundation | 879/879 | 12/12 |
| Retained scalar bitvectors | 3,227/3,227 | 12/12 |
| Retained numeric values | 3,409/3,409 | 12/12 |

The foundation gate scans the actual shared source: 4,153 Rust code lines
against 3,700 configured native lines (1.1x). The transform facade's own size
check is only six lines and is not used to claim production-source size proof.
There are no known differences, normalization or numeric tolerances.

The standalone [consumer](consumer/src/main.rs) links all seven kinds with the
previous graph, symbolic rotations, expressions and real `MemoryAccess` LEA
handles. Its normal dependency closure has no Python, original runtime or JSON
transport. All three consumer tests pass. A release subprocess also runs from
an empty directory, creating 20,000 successive transform nodes plus references
on a 256 KiB stack and exercising printers, traversal, duplication, unroll and
release. Focused shared-model tests cover raw-cache composition, wrapped
extensions, context/identity/folding, reference simplification and partial
mutation caches.

All old/shadow/new/kill-switch runs match 2,081/2,081. Shadow performs 2,081
comparisons with zero mismatches. Workspace formatting, locked clippy with
warnings denied, 119 tests and a locked release build pass. The standalone
consumer also passes locked formatting/clippy/tests/release checks.

The bridge benchmark measures 362,073 ns/scenario for the original adapter and
247,175 ns/scenario for Rust: **1.46x**. These timings include JSON/PyO3 transport
and are one workload sample, not a typed-core performance measurement. ADR-018's
different scalar corpus measured 0.83x; that historical limitation is unchanged.

Fresh native revalidation matches all 1,870 scenarios twice, with 75,817
operations per run, 17 messages and every one of the 13 reachable selected init
errors. Twenty unchanged original methods run twice, including 3,192 independent
Python/C++ query checks; all 4,106 prior graph cases match both native seams.
The original remains clean at its pinned commit, all 39 source-lock and 15
additional native inventory hashes match, and all 18 ADR-019 planning artifacts
remain unchanged.

Of the 180 earlier baseline artifacts, 175 remain byte-identical. The five
documented changes are the shared graph, workspace manifest/lockfile, foundation
diff history and rebuilt scalar verification `.pyd`. Registry package versions
and checksums, previous recordings, generated bindings and the historical
reference map are preserved. See [validation.json](validation.json) for hashes
and individual reports beside it.

Reproduce from the Ferriton root with the existing native oracle and sibling
patched rust-anything executable:

```powershell
python rust/ast-transform-integration/verify.py --run-checks
```

Without `--run-checks`, the verifier replays native observations, audits preserved
evidence, runs the release consumer and refreshes the canonical map while
checking the saved Rust reports. `rust/PORT_MAP.md` measures 11/11 current
characterization adapters with no changed originals; this is not whole-library
completion. Comparisons/logical/ITE and later graph families, engines, ARM
execution and solver/LLVM capability decisions remain downstream. The
[ADR-019 plan](../ast-transform-plan.md) is retained unchanged as historical
planning evidence; its implementation is now completed here. Stop at this
checkpoint before preparing another family's plan.
