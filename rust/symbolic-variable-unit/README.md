# ferriton-symbolic-variable

Rust consumers can use the binding-free [symbolic-variable-core](../symbolic-variable-core/README.md)
target of the same implementation. This package retains the generated Python
bridge with verification enabled by default. See [ADR-014](../semantics-leaves-integration/README.md).

Rust implementation of Triton's native `SymbolicVariable` metadata class,
completed at the 2026-11-21 [ADR-006](../DECISIONS.md) checkpoint. Metadata methods
use standard-library types and call no Python or original C++ code. The generated
PyO3 export `scenario` is temporary characterization transport.

```rust
use ferriton_symbolic_variable::port::{SymbolicVariable, VariableKind};

let mut value = SymbolicVariable::new(VariableKind::Register, 353, 7, 64, "source".into())?;
assert_eq!(value.get_name(), "SymVar_7");
value.set_comment("input register".into());
let saved = value.clone();
value.set_alias(String::new());
assert_eq!(value.to_string(), "SymVar_7:64");
assert_eq!(saved.to_string(), "source:64");
```

The API preserves all seven getters, independently mutable alias/comment, caller
supplied kind/origin/id/size, Clone/clone_from for native copy/assignment, Display
for reference/pointer stream output, and `is_less_than` for native ID-only ordering.
The three declared kind IDs are Memory=0, Register=1, Undefined=2. Widths must be
1..512; both native constructor errors are returned as `Err(String)` unchanged.
There is no implicit default constructor or ID allocator. Engine factory ID
consumption/ownership, AST evaluation and instruction execution are separate units.

## Evidence

| Check | Result |
| --- | --- |
| Recorded differential corpus | **2,392/2,392** match; no known-difference exceptions or tolerance changes |
| Explicit native workloads | **2,181**, each run twice before recording; recorder adds 211 boundary inputs |
| Observed native operations | **10,660**, including 153 zero-width errors and 431 over-512-width errors |
| Unit gate | **12/12**, with five Rust tests including full corpus replay |
| Workspace regression | **34/34** Rust tests, locked clippy with `-D warnings`, formatting and locked release build pass |
| Shadow | Full corpus passes `old`, `shadow`, `new` and original kill-switch modes; **2,392 comparisons, zero mismatches** |
| Existing checkpoint retained | Three prior corpus hashes and six prior unit/core implementation/configuration hashes unchanged |

Coverage includes every legal width for every declared kind, u64 origin and native
usize ID boundaries, error-state retention, copy/assignment/self-assignment/reset,
duplicate-ID ordering, ASCII/Unicode/NUL/control/4KB text, 180 seeded 32-operation
sequences, malformed requests and Python JSON edge cases. Original metadata-test
patterns were transcribed into native scenarios; the original x86/solver suite is
not claimed as executed. An independent review also passed 15 protocol and 400
randomized text/metadata/copy probes; these are exploratory, not extra recordings.

Reports: [validation](validation.json), [gate](gate-result.json),
[input coverage](input-validation.json), [diff](last-diff.json),
[shadow](shadow-result.json), [benchmark](bench-result.json).

The benchmark measures original **45,131 ns/scenario** versus Rust **26,518**,
**1.70x**, classified faster by the CLI's >=1.1x rule. These are complete
verification adapters including Python JSON parsing, native calls and
marshalling. This does not demonstrate a 1.70x native C++ versus Rust metadata
operation speedup.

## Oracle and transport boundary

The [native helper](../oracle-native/cpu_probe/symbolic_variable.cpp) directly
constructs and invokes the pinned original class at Triton commit
`0ff0315021c416995e169334b25eb84f818caaeb`. It uses length-aware UTF-8 conversion in
both directions, preserving embedded NUL in getters and both stream overloads.
Its source/header/enums/cpu-size fingerprints are asserted by the thin
[Python adapter](../reference/symbolic_variable.py) against
[source-lock.json](../source-lock.json). All 18 tracked original fingerprints
match, and the original worktree remains clean.

The scenario parser deliberately calls Python's standard `json.loads` via the
existing PyO3 dependency, then extracts only validated operation fields. This
preserves negative-zero integer tokens, duplicate keys, large integers and ignored
fields without implementing a Python JSON decoder as metadata behavior. It
imports no original adapter/helper from Rust. Only the test transport requires
Python; the metadata constructor/getters/setters/copy/order/Display do not.

The documented text domain is valid UTF-8 including NUL. Arbitrary invalid-UTF8
native `std::string` bytes are not represented by Rust `String`. Escaped lone
surrogates in used JSON string fields are rejected consistently; literal unpaired
surrogate characters in the Python request hit the generated PyO3 String boundary
first. Pathologically deep JSON can raise `RecursionError` in Python while the
temporary parser returns invalid request. These transport limits are outside the
recorded native metadata input domain. No generated bindings were edited.

Gate's error scanner sees the catching adapter, so its zero intentional-error
sites do not represent native error coverage; both native errors and retained
state are counted explicitly above. Its crate-local lockfile warning does not
override the authoritative workspace-root Cargo.lock checked with `--locked`.

## Repeat checks

From Ferriton root, with the patched sibling CLI for C++ `size_sources`:

```powershell
& ..\rust-anything\target\debug\rust-anything.exe gate rust/symbolic-variable-unit --json
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all -- --check
cargo build --release --workspace --locked
python rust/symbolic-variable-unit/check_shadow.py
python rust/symbolic-variable-unit/validate_checkpoint.py
```

Rebuild/re-record only when the original/helper or intended workload changes:

```powershell
.\rust\oracle-native\build.ps1
python rust/symbolic-variable-unit/record_inputs.py --check
& ..\rust-anything\target\debug\rust-anything.exe record rust/symbolic-variable-unit --inputs rust/symbolic-variable-unit/inputs.jsonl
```

The next proposed unit is Modes, after the user's go-ahead. See
[semantics-plan.md](../semantics-plan.md) for the remaining dependency waves.
