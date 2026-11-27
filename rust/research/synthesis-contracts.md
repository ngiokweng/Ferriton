# Synthesis contracts and build

The delivery unit is the [complete approved Synthesis module](../synthesis-plan.md),
from Triton commit `0ff0315021c416995e169334b25eb84f818caaeb`.
The implementation is in `ferriton-synthesis-core`; owner/scoped Context callers
are in `arm-context-core/src/synthesis.rs`. The separate `synthesis-unit`
crate is a generated Python characterization seam, outside the production
dependency closure. Original Triton is used only as a reference.

## Public API and state

`Synthesizer::new(&mut SymbolicRegistry)` borrows the existing allocator.
`synthesize(&node)` uses native defaults; `synthesize_with` accepts explicit
constant, subexpression and opaque flags. One direct instance retains its
hash-to-variable and variable-to-expression maps between calls. Context's
`synthesize` and `synthesize_default` construct a fresh engine for each call.
`CallbackContext` forwards both operations to its active owner.

`SynthesisResult` retains optional input/output handles, an independent success
flag and real integer milliseconds. Its default has null handles, false success
and zero time. `Clone` shares AST ownership and copies scalar state. Setters
do not implicitly alter the other fields. An unsuccessful native result has
no output, despite a contrary header comment; the Python wrapper returns
`None`. Production Rust preserves the implementation's result contract.

The input is deep-copied with references unrolled; variable owners stay shared.
The original source graph is retained. Oracle probing temporarily updates
concrete variable values and ancestor caches. Normal completion restores
values, while errors preserve native partial updates. Temporary variables
use the existing allocator, consume real IDs and follow weak-registry cleanup.
No private IDs, copied variable registry, alternate AST or fallback simplifier
is used.

## Algorithms, tables and features

The module ports all original passes: unary and binary oracle matching,
one-variable constant synthesis, opaque constants, iterative children synthesis,
hash-based temporary-symbol reuse and final substitution. Variable discovery,
stack traversal, visited identities, candidate order and output widening follow
the source. Native heuristic matches are deliberately finite sample matches;
they are not full equivalence proofs.

The 760 samples are generated from the pinned `oracleTable.cpp`, with the
original Apache-2.0 license retained under `synthesis-core/licenses/`.
`OracleTables` stores numeric AST keys in ordered maps and exactly forty samples
per operator. `oracle_tables()` returns process-wide defaults through a safe
`Arc<RwLock<_>>`, preserving sharing between engines without unsafe mutable
globals. `with_tables` accepts independently shared tables. Entry helpers and
operator/variable encoding metadata are public; the native encoding comparator
orders object identities, rather than field contents.

All production features default off. Without Z3, constant and opaque passes
return no result; unary/binary and children passes remain available.
With Z3 enabled, each engine owns a separate default Solver instance and uses
universal quantification over the original variable nodes. Context's selected
solver, custom implementation, timeout and memory settings do not configure
Synthesis's solver. A Bitwuzla-only build leaves the Z3-only passes disabled.
Existing Z3 4.13.3/Bitwuzla 0.11.0 libraries and binding versions are reused.

## Characterization and compatibility boundary

The exact differential includes graph text, values, hashes, levels, sizes,
types, symbolic state, variable discovery order, live registry IDs, next ID,
input preservation and reevaluation under changed inputs. It covers all eight
flag combinations, supported oracle widths and legal AST boundaries through
512 bits, shared DAGs/references, width guards and every default oracle
operator. Twelve unchanged original MBA output assertions are retained.

The native-only probe compiles the unchanged three Synthesis `.cpp` files
alongside the existing enabled library. Windows does not export its oracle
globals or result assignment operator, so those contracts cannot be observed
by importing the DLL alone. Fifteen native assertions cover default/copy/
assignment/shared result ownership, persistent-map ID reuse versus fresh
Context engines, null failed output, map order and mutable-table errors with
their retained partial values. Corresponding public Rust tests exercise these
contracts. The probe executable and source inputs are fingerprinted.

Three native/Rust guest programs execute NOT-plus-one producers, synthesize
the real symbolic result, assign it to a register and execute a consumer on
AArch64, ARM and Thumb. Their graph fields and value traces match exactly.
The native fixture's current-solver number is feature metadata; Rust tests
check that the selected solver is preserved in each feature configuration,
rather than assert the both-enabled oracle's discriminant in disabled builds.

Arbitrary null/dangling nodes, cycles, allocator failure and previously excluded
foreign graph/lifecycle/reentry states remain outside the existing typed facade.
In particular, native direct-engine reuse followed by a no-result call can
dereference a null output when persistent maps already exist; this undefined
native sequence is outside the compatibility claim. Rust does not dereference
null. Engine reuse on defined successful sequences is tested. Wall-clock
values are measured live, independently of deterministic semantic recordings.
No tolerance, known difference, semantic normalization or test waiver is used.

The independent `synthesis-integration/timing` consumer checks nine live
quantified calls in each implementation against an enclosing clock interval.
Both return nonzero integer milliseconds; these values are not deterministic
expectations. The native check allows one millisecond at the system/monotonic
clock boundary. A Rust thread also obtains the same process-wide oracle owner.
The Rust consumer has no Python or original-library dependency.

## Measured caller performance

The complete 1,068-case bridge benchmark measures 3.355 ms native versus
3.422 ms Rust per call (0.980x): Rust is about 2% slower in this run.
Separate alternating warmed samples, nine repeats each, measure oracle
0.527/0.213 ms (2.476x), constant 10.183/9.839 ms (1.035x), opaque
9.409/8.885 ms (1.059x) and children 4.755/4.536 ms (1.048x), native/Rust.
The subset samples and complete corpus have different weighting and warmup.
All include observation transport and the Python/native bridge; none establishes
isolated API or application performance. The overall slowdown is retained.

## Reproduction

From the prepared repository, use the existing native environment:

```powershell
. ./rust/solver-fixtures/dev-env.ps1
python rust/synthesis-unit/verify.py
```

The driver includes the coverage inventory, warmed workload samples, live-time
consumer and [binding-free ARM example](../arm-context-core/examples/synthesis.rs).
`--phase` selects one existing milestone phase; `--phase replays` resumes only
receipts whose fingerprints still match.

The verifier isolates phases and native replay processes, retains current
source/recording/artifact fingerprints, and preserves historical originals,
recordings and receipts. Historical solver-free replay uses the retained
Python 3.14.6 runtime; Synthesis and Solver use the separately enabled Python
3.12.9 oracle. Generated cache files left inconsistent by interrupted native
builds are rebuilt; incremental compilation is disabled in the current runner.
No source-language replacement is activated. Platform validation remains
Windows x64 MSVC; whole-library migration is still incomplete.
