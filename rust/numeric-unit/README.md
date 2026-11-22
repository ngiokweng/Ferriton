# ferriton-numeric

Rust consumers can use the binding-free [numeric-core](../numeric-core/README.md)
target of the same implementation. This package retains the generated Python
bridge with verification enabled by default. See [ADR-014](../semantics-leaves-integration/README.md).

Width-aware numeric values, completed under [ADR-008](../DECISIONS.md).
`BitVector`, `UnaryOp` and `BinaryOp` implement 1..512-bit constants and 19
arithmetic/bitwise/shift operations with existing num-bigint/num-traits crates.
Numeric methods call no Python or original code. The generated PyO3 `scenario`
export and Python JSON parser are temporary verification transport.

```rust
use ferriton_numeric::port::{BitVector, BinaryOp};
let maximum = BitVector::new(255u32.into(), 8)?;
let one = BitVector::new(1u32.into(), 8)?;
assert_eq!(maximum.binary(BinaryOp::Add, &one)?.value().to_string(), "0");
# Ok::<(), String>(())
```

| Check | Result |
| --- | --- |
| Exact recorded diff | **3,409/3,409** scenarios |
| Explicit workloads | **3,198**, each run twice; 211 generated recorder boundaries |
| Native operations | **68,882**, all 512 widths and 20 operation names |
| Original tests | **1,736** captured calls from 18 original test methods; 687 distinct requests |
| Native errors | **229** observations, **18** distinct exact messages |
| Gate | **12/12**; five Rust tests including complete corpus replay |
| Workspace | **43/43** tests; fmt, locked clippy `-D warnings`, locked release build pass |
| Shadow | All cases pass old/shadow/new/original kill-switch; **3,409 comparisons, zero mismatches** |
| Retained | Five prior corpora and implementations/configurations retain baseline hashes |

Evidence: [validation](validation.json), [gate](gate-result.json),
[diff](diff-result.json), [coverage](input-validation.json),
[original tests](original-test-capture.json), [shadow](shadow-result.json),
[workspace](workspace-checks.json), [benchmark](bench-result.json).

The verification benchmark averages **246,180 ns** original versus **37,393 ns**
Rust per scenario, **6.58x**. It includes JSON/Python/native transport and original
AST construction/evaluation; it is not a raw C++ arithmetic benchmark. No known
differences, float tolerances or normalization were added.

Construction masks to width; arithmetic wraps. Division by zero is defined:
unsigned division returns the width mask; signed division returns 1 for negative
numerators, otherwise the mask. Remainders return the numerator. Signed remainder
and modulo preserve their different sign rules and native fixed-512-bit
intermediate overflow. Shifts use the low 32 bits of their count.

Native OR's width check compares child 0 to itself and leaves its output unmasked.
It accepts mismatched widths: a width-1 OR width-8 can evaluate to 129 while
retaining width 1. This quirk is preserved. See the
[source evidence and shared CPU design](../research/numeric-and-architecture-contracts.md).

The [adapter](../reference/numeric.py) calls the pinned non-Boost native AST
constant evaluator. Its pyd hash and eight source hashes are pinned in
[numeric-oracle.json](../semantics-planning/numeric-oracle.json). Source-lock also
pins the original test source; all 29 tracked hashes match the clean original at
`0ff0315021c416995e169334b25eb84f818caaeb`.

C++ class methods cannot use the tool's Python function instrumentation.
[capture_original_tests.py](capture_original_tests.py) observes actual native calls
in 18 unchanged original numeric test bodies, using an AArch64 fixture because
the oracle's Capstone enables ARM only. Every captured result is checked against
the adapter; signed Python inputs become uint512 bit patterns. Solver comparisons
are unavailable. Unique captured calls join boundary/sign/cartesian/seeded inputs;
every explicit workload runs twice before recording.

Native errors are observation rows, allowing later operations to run. Gate's
adapter-level error check reports no uncaught errors; validate_checkpoint.py
explicitly audits all 229 native failures. The corpus observes independent
constant-input operations. Graph composition, shape, hashes, printers, ownership,
mutation and references remain for the AST checkpoint. Comparisons, extracts,
extensions, concatenation, byte swap and mode-dependent rotations remain later
work. This is distinct from architecture `BitsVector` range metadata. Shared CPU
integration is designed but not implemented at this checkpoint.

Python stdlib JSON preserves duplicate keys, negative zero and ignored deep or
nonstandard values. Literal Python requests with unpaired surrogates fail at the
generated PyO3 String boundary; escaped surrogates in ignored fields work. Finite
recordings do not prove every possible composition or other numeric backend.

Repeat validation from Ferriton root:

```powershell
& ..\rust-anything\target\debug\rust-anything.exe gate rust/numeric-unit --json
python rust/numeric-unit/check_shadow.py
python rust/numeric-unit/validate_checkpoint.py --run-workspace
```

The sibling CLI supports native `size_sources`; accounting uses ast.cpp without
claiming its other behavior is ported. Workspace Cargo.lock is authoritative.
To deliberately capture updated workloads, run capture_original_tests.py,
record_inputs.py --check, then `rust-anything record rust/numeric-unit --inputs
rust/numeric-unit/inputs.jsonl` before revalidating.

Next checkpoint: plain Rust CPU targets and a single consumer linking both,
followed by shared typed operands and the coupled graph core, after the next
user go-ahead.
