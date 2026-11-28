# R11: Every AArch64 libc guest symbol executes through public consumers

The complete 79,935-byte AArch64 image and all 79 symbols were already present.
This continuation adds execution evidence for **79/79 entry points**, including
the compiler-runtime helpers, the `none` no-op, allocator functions and stateful
tokenizers. It runs the unchanged guest instructions through `ArmContext`;
there is no host-libc replacement or native fallback in production.

The source-signature-aware input corpus contains 381 scenarios with 393 real
calls. All calls return normally within the 8,192-instruction bound. Including
generated malformed-request cases, all 592 recorded cases match the original
exactly. Two independent native repeats also match every recorded result.
The source runtime is rebuilt from `D:/Github/Triton` at the pinned commit
`0ff0315021c416995e169334b25eb84f818caaeb`, against Capstone 5.0.7.
The native image and symbol catalog equal the embedded production assets.

The consumer compares X0–X30, SP, PC, instruction counts, fault/return status,
path-constraint counts, the result AST's value/width/symbolic status, declared
input/output/pointer-slot memory and every changed byte in the entire image.
It preserves caller state between calls. `strsep` receives a real pointer slot;
`strtok_r` receives persistent save storage; `strtok` retains its image-local
state. `free` receives a previous successful allocation and is followed by
reuse and a further allocation. `__divmoddi4` receives both real remainder
storage and a null remainder pointer. Numeric helpers use their actual source
signatures. Undefined C inputs such as zero arguments to clz/ctz and signed
overflow are excluded from the finite contract.

The new gate passes 14/14, including 592/592 exact behavior checks and two Rust
tests with six assertions. The generated shadow runs all 592 cases in default,
old, shadow and new modes; both comparing modes load the Rust module and
perform 592 comparisons with zero mismatches. No known differences, float
tolerance or source activation is introduced. Original libc recordings and
all earlier evidence remain unchanged.

The expanded fixture's initial bridge-inclusive timing was 9.221 ms native
versus 14.321 ms Rust (0.644x), including full-image loading/readback, execution
and JSON observations. That pre-optimization receipt is retained. R12 owns the
subsequent shared memory-path optimization and final performance report. This
verification establishes finite execution coverage of every symbol; it does
not establish every possible argument or malformed guest pointer.

Reproduce the source-aware inputs and the new module's verification:

```powershell
python rust/libc-stubs-execution-fixtures/generate.py
python rust/libc-stubs-execution-unit/verify.py
```

`verify.py --native-dir <folder>` selects a rebuilt native module directory.
The default is the new machine's isolated baseline build under
`target/migration-audit-r11-r13/native/triton-baseline/src/libtriton/Release`.
The committed recording is kept; record from the original when intentionally
creating a fresh recording:

```powershell
$env:FERRITON_TRITON_MODULE_DIR = '<native module directory>'
rust-anything record rust/libc-stubs-execution-unit --count 200 --inputs rust/libc-stubs-execution-fixtures/inputs.jsonl
```

[Input inventory](../libc-stubs-execution-fixtures/inventory.json) |
[Native repeats and provenance](../libc-stubs-execution-integration/native-repeats.json) |
[Diff](../libc-stubs-execution-integration/diff.json) |
[Gate](../libc-stubs-execution-integration/gate.json) |
[Shadows](../libc-stubs-execution-integration/shadows.json) |
[Initial timing](../libc-stubs-execution-integration/bench-before-memory-optimization.json) |
[Validation](../libc-stubs-execution-integration/validation.json)
