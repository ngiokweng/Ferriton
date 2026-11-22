# Fixed-address SymbolicEngine MEMORY_ARRAY implementation

ADR-038 implements the user-approved [ADR-037 unit](../symbolic-array-memory-plan.md).
The production model remains `SymbolicRegistry` in
`../ast-foundation-unit/src/port.rs`, also compiled as the binding-free
`ferriton-ast-foundation-core`. The new `symbolic-array-memory-unit` is a
generated PyO3 verification facade. No second symbolic engine, CPU storage,
registry dependency or solver is introduced.

## Measured checkpoint

- Exact new diff: **377/377**, no known differences and no tolerance.
- Twenty retained adapters rebuilt: **30,221/30,221** exact cases.
- Seventeen directly affected gates: **12/12 each**, including the new facade,
  foundation, array, byte memory, both CPUs and architecture values.
- Shadow: **377/377** in old, shadow, new and original-override modes;
  **377 comparisons, zero mismatches** in shadow mode.
- Bridge benchmark, at least 1,500 ms per side: **421.73 us native versus
  320.85 us Rust per case, 1.31x**. Compilers had finished before measurement.
- Locked/offline workspace fmt, all-target check, Clippy with warnings denied,
  **549 tests** and release build pass. Isolated core tests pass **12/12**;
  verification-only observer compilation passes with ARM observer features off.
- The standalone consumer passes fmt/check/clippy, **2/2 release tests**, release
  build and the small-stack subprocess on both ARM cores.

The measured adapter map is **21/21** with no upstream changes. This counts
Python characterization seams and does not imply complete C++ engine coverage.

## Implemented contract

The registry owns an optional current array expression. An array-mode read
allocates the initial empty ARRAY lazily; enabling the mode does not import
concrete bytes. Symbolization and scalar assignment append byte STORE and
REFERENCE expressions from high byte to low byte. Concretization reads the
actual CPU bytes and appends stores in increasing wrapped u64 address order.
Expression IDs, comments, origins, zero scalar array widths and retained
handles follow the pinned native contract.

Array indexes use the CPU GPR width: ARM32 indexes alias at 32 bits while CPU
addresses, byte-map keys and origins remain u64 on both architectures. The
existing ARRAY/STORE/SELECT graph supplies evaluation, hashing, levels and all
three printers. Fixed numeric SYMBOLIZE_LOAD retains the native addition shape.
Array-mode reads bypass aligned entries, and array-mode invalidation preserves
an old aligned owner for later bitvector-mode reads. Mixed-mode byte maps can
contain array roots and produce the native CONCAT failure.

Two existing graph gaps exposed by the new corpus are repaired: CONCAT rejects
array children in native validation order while retaining partial caches and
earlier parent links, and Pcode prints array references as `Memory`. Focused
shared-source tests cover both repairs; old recordings remain unchanged.

`MemoryState` now requires `gpr_bit_size()`, implemented by the existing ARM32
and AArch64 CPUs. Memory AST/value reads require `&mut SymbolicRegistry` because
they can allocate. Range/byte/access concretization now receives the actual
CPU and returns `Result`; Context-style area writes also return `Result`.
All workspace callers and existing byte-memory tests are adapted explicitly.
A rejected concrete scalar write occurs before symbolic state changes.

## Evidence and preservation

[validation.json](validation.json) collects the measured final results,
individual command transcripts and check outcomes. `commands.json` retains
the build/check timings and exit statuses. `first-diff.json` preserves the
initial six mismatches; `diff-fixed.json` records 377/377 exact agreement with
no known differences or tolerance. The new recording was captured before
production edits and is fingerprinted by `initial-recording.json`.

The native audit repeats all 158 ARM scenarios ten times, compares Rust to the
unchanged observations and runs 1,212 independent assertions per corpus run.
It reruns the three original method bodies twice per ARM target, replays all
30,221 retained native cases, and rechecks the pinned module, clean tracked
oracle worktree, 39 source-lock hashes and 15 selected source hashes.
See [native-evidence.json](native-evidence.json).

`baseline.json` and `before.zip` preserve 852 pre-implementation artifacts.
The final audit permits only the approved shared model, CPU trait plumbing,
byte-memory call sites, workspace member/lock entry and current checkpoint
documentation. It verifies every other artifact, all prior recordings,
original adapters, generated bindings and historical planning results.
`approved-changes.patch` exposes the complete delta to those original files.
Existing lockfile package records remain identical; only the new local facade
is added. [source-audit.json](source-audit.json) records the selected native
contract windows, shared-model delta and all nine observed native errors.

The new facade passes its ordinary CLI gate. Retained native-source size
checks use the same source-built CLI fingerprint documented by ADR-027/029,
recorded again in [tool.json](tool.json). The installed stock CLI ignores
the existing `size_sources` setting and reports a false Python-adapter size
failure for architecture-values. That attempt is preserved in
`gate-architecture-values-stock.json`; no old configuration, recording or
size threshold is changed. Every required gate must pass all twelve checks
with the documented tool. The root workspace lockfile is checked separately
with `--locked`; the CLI's crate-local lockfile warning is retained verbatim.

## Binding-free consumer

The standalone [consumer](consumer/src/main.rs) uses both actual CPU cores and
the shared typed registry. Its normal memory calls need neither Python,
JSON observations nor Triton. The AST core's normal dependency tree contains
no PyO3 or serde_json. The CPU cores retain their preexisting serde_json and
Capstone decoder dependencies; this checkpoint does not claim a JSON-free CPU
crate or remove that established decoder API. Both dependency trees are saved.

On each architecture, a release subprocess runs a 256 KiB thread stack with
10,000 STORE nodes and their REFERENCE ancestry (over 20,000 levels), five
retained read snapshots, traversal, evaluation, unrolling, all three printers
and complete context release. Address diversity is bounded to four bytes to
avoid quadratic copying of growing sparse maps. This is a bounded stress test,
not a claim about arbitrary native histories or instruction throughput.

## Reproduce

From the workspace root, with the pinned native oracle and the fingerprinted
tool in `tool.json` available:

```powershell
rust-anything build rust/symbolic-array-memory-unit
rust-anything diff rust/symbolic-array-memory-unit --json
python rust/symbolic-array-memory-integration/checks.py retained
python rust/symbolic-array-memory-integration/checks.py gates
python rust/symbolic-array-memory-integration/checks.py workspace
python rust/symbolic-array-memory-integration/checks.py consumer
python rust/symbolic-array-memory-integration/checks.py bench-shadow
python rust/symbolic-array-memory-integration/verify.py --native
python rust/symbolic-array-memory-integration/verify.py --final
```

Run the benchmark after compiler workloads finish. It includes the JSON/PyO3
observation boundary and provides no typed-core performance claim. Shadow
checks replay all 377 cases in old, shadow, new and original-override modes.
No production caller is switched to a shadow adapter here.

The historical ADR-037 verifier audits a pre-implementation baseline and will
reject these authorized source changes. Keep it and its reports unchanged;
use this implementation verifier for the current checkpoint. `setup.py` and
`configure.py` are one-time initializers and refuse to overwrite their captures.

## Remaining boundary

Effective-address construction, symbolic-index instruction effects, engine
memory copy/removal, remaining native area overloads, callbacks, taint and ARM
instruction execution require separate characterization and approval. This
unit covers fixed numeric addresses with no preexisting LEA. Allocation-failure
behavior, solver/LLVM services and whole-library cutover remain outside this
checkpoint. Stop after ADR-038 before beginning the next unit.
