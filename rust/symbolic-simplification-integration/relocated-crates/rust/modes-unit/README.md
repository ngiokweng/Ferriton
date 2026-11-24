# ferriton-modes

Rust consumers can use the binding-free [modes-core](../modes-core/README.md)
target of the same implementation. This package retains the generated Python
bridge with verification enabled by default. See [ADR-014](../semantics-leaves-integration/README.md).

Rust implementation of Triton's native `Modes` flag storage and all 12 declared
`mode_e` IDs, completed at the 2026-11-21 [ADR-007](../DECISIONS.md) checkpoint.
`Modes` methods use Rust standard-library types and call no Python or original
C++ code. The generated PyO3 `scenario` export is verification transport.

```rust
use ferriton_modes::port::{Mode, Modes};

let mut modes = Modes::new();
assert!(modes.is_mode_enabled(Mode::PcTrackingSymbolic));
modes.set_mode(Mode::TaintThroughPointers, true);
let saved = modes.clone();
modes.clear_modes();
assert!(!modes.is_mode_enabled(Mode::PcTrackingSymbolic));
assert!(saved.is_mode_enabled(Mode::TaintThroughPointers));
modes.clone_from(&saved);
```

`new`/`Default` enable only PC tracking. `clear_modes` removes every flag, including
that default. Enabling/disabling is idempotent and affects only its selected mode.
`Clone` and `clone_from` preserve independent copy/assignment semantics, including
empty sets. Mode-dependent AST, symbolic, taint and instruction effects belong to
their engine units; this checkpoint only implements storage and queries.

| Check | Result |
| --- | --- |
| Recorded differential corpus | **4,707/4,707** match exactly |
| Explicit native workloads | **4,496**, each run twice; recorder adds 211 boundaries |
| Native operations observed | **62,751**, including 1,718 explicit queries |
| Flag states | All **4,096** subsets, including copies and assignment after clear/reset |
| Unit gate | **12/12**; four Rust tests, including complete corpus replay |
| Workspace regression | **38/38** Rust tests; formatting, locked clippy `-D warnings` and locked release build pass |
| Shadow | All cases pass old/shadow/new/original kill-switch; **4,707 comparisons, zero mismatches** |
| Prior checkpoint retained | Four prior corpus hashes and 17 implementation/configuration hashes unchanged |

Reports: [validation](validation.json), [gate](gate-result.json),
[diff](diff-result.json), [input coverage](input-validation.json),
[shadow](shadow-result.json), [workspace checks](workspace-checks.json),
[benchmark](bench-result.json). No known-difference exceptions, normalization or
float tolerances were introduced. The native methods contain no intentional
error paths; malformed transport requests are rejected before any operations run.

The measured verification scenario averages are original **28,103 ns** and Rust
**14,370 ns**, **1.96x**, classified faster by the CLI's >=1.1x rule. These include
JSON decoding/serialization, Python/native bridges and both saved/current-state
observations. They do not establish a raw C++ versus Rust mode-operation speedup.

## Source and API boundary

The [native helper](../oracle-native/cpu_probe/modes.cpp) calls the original class
directly, including its copy constructor and assignment. It queries each declared
mode after every operation rather than exposing unordered-set iteration. Its
source/header/enum fingerprints are checked by the [thin adapter](../reference/modes.py)
against [source-lock.json](../source-lock.json). All **21** tracked original hashes
match the clean pinned Triton checkout at
`0ff0315021c416995e169334b25eb84f818caaeb`.

The adapter admits only the 12 declared IDs and strict bool flags. Rust exposes
the corresponding typed enum; arbitrary native enum casts are outside this API.
Mode values are private bits, so the implementation needs no allocator or hash
iteration emulation. The gate size comparison uses native `modes.cpp` plus
`modesEnums.hpp`, corresponding to both Rust types: 201 Rust code lines for 59
configured source lines, within the 3x + 50 allowance.

The test parser uses Python stdlib `json.loads` through existing PyO3, preserving
integer -0, duplicate keys and ignored nonstandard/deep values. It imports no
original adapter or helper. Literal Python request strings containing unpaired
surrogates fail at generated PyO3 String conversion; escaped surrogates in ignored
JSON fields are supported. The finite native corpus exhausts flag subsets, not
the behavior of future mode-dependent engines. No generated bindings were edited.

## Repeat checks

From the Ferriton root, with the sibling CLI supporting native `size_sources`:

```powershell
& ..\rust-anything\target\debug\rust-anything.exe gate rust/modes-unit --json
python rust/modes-unit/check_shadow.py
python rust/modes-unit/validate_checkpoint.py --run-workspace
```

Rebuild/re-record only after changing original/helper sources or workloads:

```powershell
.\rust\oracle-native\build.ps1
python rust/modes-unit/record_inputs.py --check
& ..\rust-anything\target\debug\rust-anything.exe record rust/modes-unit --inputs rust/modes-unit/inputs.jsonl
```

The next checkpoint is wave 1's numeric/shared CPU and architecture type contracts
in [semantics-plan.md](../semantics-plan.md), after the user's next go-ahead.
