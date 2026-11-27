# Complete Synthesis module migration proposal

Status: complete under ADR-141, 2026-11-27. The user approved this plan and its
one complete module unit under rust-anything step 1. The entire inventory and
acceptance checklist is delivered in the [checkpoint](synthesis-unit/CHECKPOINT.md)
and [validation](synthesis-integration/validation.json): 1,068 exact new cases,
345,285 final native/Rust replay cases across 86 adapters, passing gates,
features and builds, and the disclosed overall benchmark slowdown.
Claim `codex-synthesis-2026-11-27` is closed. The original proposal below retains
the approved scope and rationale; no next module is claimed. One approval covered
all internal steps, following ADR-137 and [port rules](RULES.md).

## Scope and first unit

Port the complete Triton Synthesis module: `Synthesizer`, `SynthesisResult`,
its oracle entry types and default tables, all internal synthesis passes,
and owner/scoped ARM Context callers. Reuse the existing shared AST,
symbolic registry and Solver implementation. The original source is commit
`0ff0315021c416995e169334b25eb84f818caaeb` at
`rust/oracle-native/triton-pinned`.

Production remains binding-free Rust apart from the already accepted native
SMT libraries. Constant and opaque-constant synthesis require the existing
`z3` feature, exactly as native code does. Oracle-based unary/binary and
children synthesis must also work without any SMT backend. A Bitwuzla-only
build must not enable native Z3-only passes. Synthesis owns its own solver;
changing Context's selected solver or resource settings does not configure
that separate instance.

Keep Python/C++ reference implementations, verification scripts and bindings
in their source languages. Existing x86 execution, LLVM, unsupported graph
alias/lifecycle states and release-target boundaries remain outside this
module. Architecture-independent expressions from original x86 tests are
reused on ARM; their x86 machine-code execution is not a new ISA commitment.

## Source and contract inventory

Paths below are relative to the pinned source's `src/libtriton/` unless
stated otherwise. [Source inventory](synthesis-planning/source-inventory.json)
records current hashes and implementation entry-point locations.

| Source | Contracts delivered together |
| --- | --- |
| `engines/synthesis/synthesizer.cpp:25-94`, `includes/triton/synthesizer.hpp` | Constructor, independent solver, persistent per-instance maps, defaults `constant=true/subexpr=true/opaque=false`, input-preserving deep copy with references unrolled, dispatch by variable count/level, result state and elapsed milliseconds. Context constructs a fresh instance on each call; direct engine reuse retains its maps. |
| `synthesizer.cpp:97-170` | Opaque-constant universal quantification; one-variable constant search in the exact six-candidate order; allocated variable IDs and lifetimes; size guards, model extraction, replacement position and feature-disabled no-result behavior. |
| `synthesizer.cpp:173-330` | All three unary and sixteen binary oracle operators, variable discovery order, native numeric-enum table ordering, sample order, supported widths, unequal-width rejection, the 8-bit byte-swap exclusion, output width handling, concrete-value injection/restoration and failures. |
| `synthesizer.cpp:333-447` | Iterative children passes, stack/visited order, reference handling, immediate child replacement, hash-based subexpression reuse, temporary variable allocation, substitution and persistent-map behavior. |
| `engines/synthesis/oracleTable.cpp`, `includes/triton/oracleEntry.hpp` | Exact default 120 unary and 640 binary entries: 40 per operator, ten per width 8/16/32/64. Include entry/encoding helpers and the externally visible table contract; characterize any supported table mutation with a native-only probe rather than assume declaration order or immutable native globals. Preserve license/source provenance for ported data. |
| `engines/synthesis/synthesisResult.cpp:16-79`, `includes/triton/synthesisResult.hpp` | Default null input/output, false success and zero time; all four setters/getters; copy/assignment sharing of AST handles and independent scalar fields. The implementation leaves failed output null despite the header's fallback-to-input comment. |
| `context/context.cpp:1365-1368`, `includes/triton/context.hpp:685-688` | `checkSymbolic` precedence, shared registry/AST ownership, temporary engine construction, all flags, engine removal/reset/architecture changes, and scoped callers without retained mutable borrows. |
| `bindings/python/objects/pyTritonContext.cpp:3318-3376` | Characterization API validates node/boolean arguments and returns `None` on failure. It discards the native result object's input/success/time fields; use C++ probes for those contracts rather than invent Python observations. |
| `src/testers/unittests/test_synthesizer.py`, `src/examples/python/synthesizing_obfuscated_{expressions,code}.py` | Original MBA, mask, byte-swap, opaque and nested-expression workloads. Capture original test calls where runnable and add equivalent ARM32/Thumb/AArch64 execution consumers for the machine-code example. |
| `ast/ast.cpp:3611-3634`, `:3717-3752`, `includes/triton/astEnums.hpp`, `src/scripts/gen_oracle_table.py` | Source rationale for cloning/unrolling, variable identity/search order, numeric operator ordering and table generation. The generator is reference provenance, not a production random-table replacement. |

## Tool analysis and baseline

[Native C analysis](synthesis-planning/analyze-native-c.json) reports six
wave-0 units: the unrelated MD5 fixture is `start_here`; five header/target
units are `keep`; none are `blocked`. There are four parse errors. The C
analyzer omits the C++ Synthesis implementation, so those recommendations
cannot schedule this module. A fresh repository-level analysis instead
detects Python verification infrastructure (276 units) and recommends
existing fixtures, not missing production C++. Use the source inventory
above for the complete module and the following internal wave order.
There is no CodeGraph index in this repository or the pinned source.

The source pin's worktree is clean. Current production has no Synthesis
entry point in ARM Context, Solver or shared AST code. Reuse these existing
interfaces rather than create a second expression or variable system:

- `arm-context-core`: owner/scoped APIs, symbolic-engine guards and registry.
- `ast-foundation-core` (compiled from `ast-foundation-unit/src/port.rs`):
  `NodeHandle`, context/variable handles, `duplicate`, `search`, `set_child`,
  hashes, variable-value updates and quantified AST construction.
- `solver-core`: an independent `SolverEngine`, models and Z3 translation;
  existing Z3 0.25.0/z3-sys 0.14.2 with native Z3 4.13.3. Existing Bitwuzla
  feature/build inputs remain available for the feature matrix.

No new third-party dependency is proposed. The analyzer has no suitable
C++ dependency-fit table for this module; it establishes neither missing
crates nor behavioral compatibility. Existing bindings/libraries have
already passed the Solver milestone, and the enabled native oracle loads
for Synthesis. Their suitability for every Synthesis path still requires
the new differential corpus. There is no identified infrastructure blocker.

[Enabled smoke](synthesis-planning/native-enabled-smoke.json) and
[disabled smoke](synthesis-planning/native-disabled-smoke.json) each repeat
16 native ARM32/AArch64 scenarios twice without differences. They exercise
unary, binary, constant, constant-off, opaque, children, unsupported-width
and no-match paths, plus the unconfigured-Context guard. Input text and
original variable values remain unchanged for these successful calls.
With Z3 enabled, `-~x` becomes `x + 1` and the opaque identity becomes zero;
without Z3 those two return `None`. Children synthesis still succeeds
without Z3. Constant/opaque/children paths consume an ID even when their
temporary variables disappear from the live registry. These are planning
witnesses, not exhaustive coverage or Rust differential tests.

## Internal order within the one module

| Wave | Work | Evidence |
| --- | --- | --- |
| 0 | Preserve the existing milestone and file hashes; extend native observations into one module adapter and native-only result/engine/table probes. Analyze and bridge that adapter with rust-anything. Record generated/domain inputs and original test calls, then repeat the corpus before production edits. | Original input/output/state/error recordings, native build and source fingerprints, native-only API coverage and repeatability. |
| 1 | Implement result/engine types, exact oracle data/order, unary/binary dispatch, Z3 constant/opaque passes, children replacement/maps/substitution and all shared state effects. | Source-derived Rust unit tests plus focused exact differential checks. Keep verification adapter implementation in generated `src/port.rs`; regenerate bindings after signature changes. |
| 2 | Integrate owner/scoped Context APIs and lifecycle/ARM execution consumers; complete every contract row above. | Public binding-free tests on AArch64, ARM and Thumb; affected AST, registry, Solver and Context suites; native probes for contracts unavailable through Python. |
| 3 | Run the module integration milestone once the implementation is complete. | `build`, exact `diff`, bridge-inclusive `bench`, `shadow`, `gate`; affected retained gates, all retained native/Rust corpora, workspace checks/builds and refreshed measured map. |

Prefer the existing production cores. A single `synthesis-core` crate is
justified if required to own the direct engine/API dependency on Solver
without introducing a shared-AST dependency cycle; otherwise use the
existing Context boundary. Do not add a production crate or adapter for
each API. Finish the authorized whole module before another delivery or
approval checkpoint.

## Acceptance and compatibility risks

- Preserve native heuristic behavior. Oracle matches compare ten concrete
  samples for the relevant width, not a proof of expression equivalence.
  Do not replace them with an algebraic simplifier or strengthen matching
  in a way that changes selected outputs. Preserve native output operand
  order and the exact six-candidate constant order.
- Exercise every default operator at 8/16/32/64 bits, 8-bit byte-swap's
  guard, other legal AST widths through 512 bits, unequal variable widths,
  narrower/wider outputs, depth <=2, zero/one/two/three-or-more variables,
  repeated variables/DAGs, references, and all eight flag combinations.
  Output width quirks must be recorded before choosing a Rust implementation.
- Characterize all original MBA examples, including `x ^ 0x5c`,
  `z & 0xffff00`, byte-swap/XOR/addition and opaque constants. Check actual
  output graph/text in all existing representations, evaluation, hashes,
  levels and identity relations that the source makes observable.
- Preserve input graph structure and variable handles, values before/after,
  consumed IDs, weak-registry cleanup and temporary-variable ownership.
  Failed searches allocate variables too. Record error/partial-state paths;
  the native restoration code runs at the normal tail, so do not assume
  rollback on exceptions. No new unconditional cleanup policy is authorized.
- Cover repeated use of a direct engine versus fresh Context instances,
  equal-hash reuse, repeated children passes, nested substitutions,
  retained result copies and mutation through shared AST handles. Probe
  native crash-prone inputs/sequences in isolated subprocesses. Arbitrary
  null/dangling pointers and undefined native behavior are outside the
  existing safe typed facade; document any such boundary explicitly.
- An AArch64/ARM/Thumb public workload must derive a symbolic MBA AST
  from supported executed instructions, synthesize it, evaluate both
  versions under changed inputs, and use the synthesized result in the
  existing symbolic assignment/execution flow. Merely printing a manually
  constructed expression does not establish caller integration.
- Preserve missing-symbolic-engine errors and lifecycle precedence. Check
  repeated calls, architecture switching, removal/reinitialization, retained
  input/result owners, mode settings, custom Context solver selection and
  callback-scoped access within existing lifetime/reentry limits.
- Result time is actual elapsed integer milliseconds. Compare deterministic
  semantic fields exactly; measure and validate live timing separately as
  in Solver. Do not hard-code time, normalize recorded semantic outputs,
  edit recordings or introduce a tolerance/known difference without approval.
- Both-enabled, Z3-only, Bitwuzla-only and no-backend configurations must
  compile and follow native feature gating. Preserve the existing dependency
  pins, enabled/disabled oracles, old recordings and gate receipts.

## Test impact and completion

Focused development checks cover new Synthesis tests and affected callers:
shared graph cloning/search/references/set-child/value updates, registry
allocation/cleanup, Z3 quantifiers/models, Context lifecycle, scoped
callbacks, symbolic assignment and ARM execution. Reuse retained AST
transform, predicate, registry, allocation, Solver, Context and execution
corpora/gates when their code is affected. Broaden immediately if shared
changes leave impact uncertain.

At the module milestone, require every new recorded case to match and all
new/affected gates to pass; run every retained native/Rust corpus with
current source/recording/DLL hashes. Run workspace fmt, locked offline
all-target check, warnings-denied Clippy, tests and debug/release builds,
and the four backend feature configurations using
`solver-fixtures/dev-env.ps1`. Retain bridge-inclusive benchmark numbers
for both solver-free and Z3 paths, shadow-mode mismatch counts and public
consumer results. Report any slowdown explicitly. Preserve historical
receipts and use a current verifier for new results. Completion requires
passing `gate`, the full module contract and the measured milestone;
the next module waits for a separate go-ahead. Source activation is not
part of this proposal.

Reproduce the planning evidence from the repository root:

```powershell
python rust/synthesis-planning/inventory.py
& ./target/solver-native/venv/Scripts/python.exe rust/synthesis-planning/preflight.py --oracle enabled --out rust/synthesis-planning/native-enabled-smoke.json
& ./rust/context-lea-planning/native-build/venv/Scripts/python.exe rust/synthesis-planning/preflight.py --oracle disabled --out rust/synthesis-planning/native-disabled-smoke.json
```
