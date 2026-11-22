# Non-array AST statements and bindings checkpoint

ADR-024 completes the approved six-kind plan after ADR-023. The existing
`ferriton-ast-foundation-core` now supports all **52 non-array kinds**, adding
ASSERT, COMPOUND, DECLARE, FORALL, LET and STRING to its one shared graph.
The verification-only `ast-statement-unit` facade imports that same source;
production consumers use the binding-free core target.

STRING preserves native C++ length-aware UTF-8 bytes and embedded NUL, with
the accepted Windows signed-char hash behavior. Original Python constructor
truncation at NUL remains a separately documented transport boundary. LET
copies raw body caches without alias substitution; only FORALL is logical
among these six kinds, and its evaluation is always zero. COMPOUND/STRING and
appropriate LET bodies preserve defined zero-width metadata. Context selection,
non-folding factories, identity, extra children, counted weak parents, errors
after committed mutations, reference snapshots and all three printers retain
the characterized native behavior.

| Unit | Exact recorded diff | Gate |
| --- | ---: | ---: |
| New statements/bindings | 994/994 | 12/12 |
| Retained predicates/logical/ITE | 1,554/1,554 | 12/12 |
| Retained transforms | 2,081/2,081 | 12/12 |
| Retained scalar bitvectors | 3,227/3,227 | 12/12 |
| Retained foundation | 879/879 | 12/12 |
| Retained numeric values | 3,409/3,409 | 12/12 |

The foundation gate scans the actual production graph: **5,658 Rust code
lines** against 4,907 native lines across eight configured AST/context,
expression/memory, collection-header and printer sources. The six-line facade
size check is not production-source evidence. Native validation additionally
requires all ten selected initialization errors and all three DECLARE printer
throw sites to be observed and exactly replayed; adapter-level error checks
alone do not measure these embedded graph errors.

All 994 cases were recorded before Rust edits and remain byte-identical to
[initial-cases.jsonl](initial-cases.jsonl). They include the 783 retained
planning scenarios, original unchanged-method inputs and generated boundary
inputs. There are no supplemental recordings, known differences, normalization
or numeric tolerance. Generated bindings remain tool-owned and unchanged.

Seven focused shared-model tests cover signed-byte/NUL hashes, logical
categories, contexts/modes/identity, raw and zero-width LET caches, STRING
extra-child registration versus copying, committed errors and recovery,
parent multiplicity and live variable-alias printers.

The standalone [consumer](consumer/src/main.rs) links all 52 kinds, expressions
and real MemoryAccess LEA handles. It checks typed string access, new-kind
search, metadata widths, contexts/aliases, references, extra children and error
recovery. Its normal dependency closure excludes Python, the original runtime
and JSON verification transport. Three consumer tests and locked
fmt/clippy/tests/release checks pass. In an empty-directory release subprocess,
it constructs 20,000 mixed statement/binding/quantifier/predicate/scalar/
transform/reference nodes on a 256 KiB stack, then renders all three formats,
traverses, searches, duplicates, unrolls and releases them. Weak context expiry
confirms reclamation after native-equivalent anchor garbage processing.

All six full corpora pass old/shadow/new/kill-switch replays. This yields
12,144 shadow comparisons and zero mismatches. Locked workspace formatting,
clippy with warnings denied, **222 tests** and release build pass.

The new bridge workload measures 5,114,726 ns/scenario for the original and
4,559,179 ns/scenario for Rust: **1.12x**. JSON/PyO3 transport is included;
typed-core performance remains unmeasured. Historical scalar 0.83x, transform
1.46x and predicate 1.18x results describe different workloads and stay intact.

The [verifier](verify.py) reproduces the 783 native scenarios ten times each
over five paired allocation histories (39,574 operations/run), three complete
unchanged original methods with 1,032 independent Python/C++ checks, the string
boundary evidence and all 7,741 prior native graph cases. It audits the clean
pinned original, all 39 source-lock and 15 native inventory hashes, exact
planning artifacts, unchanged prior recordings/generated bindings and the
670-artifact baseline. [before.zip](before.zip) preserves the original bytes of
each deliberately changed baseline file; all other baseline artifacts remain
exact at their existing paths. [validation.json](validation.json) lists each
change and verifies unchanged registry dependency identities.

Reproduce from the Ferriton root using the existing native oracle and sibling
patched rust-anything executable:

```powershell
python rust/ast-statement-integration/verify.py --run-checks
```

Without `--run-checks`, the verifier audits saved Rust reports, replays native
evidence, checks preservation, runs the release consumer and refreshes the
canonical map. The map measures thirteen characterization adapters, all ported
and none stale; it is not a complete C++ engine inventory.

The [plan](../ast-statement-plan.md) and ADR-023 remain historical planning
evidence. ARRAY/SELECT/STORE and array declarations, engines, callbacks/Context,
IR and ARM execution remain open. Invalid FORALL binder printing, malformed
arity printing, cycles, raw pointer UB, address-dependent failing-sibling
progress, invalid UTF-8, other platforms and allocation failure retain the
approved exclusions. Solver/LLVM capabilities and whole-library cutover remain
separate decisions. Stop at this implementation checkpoint.
