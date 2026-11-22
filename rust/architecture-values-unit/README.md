# Shared architecture value types

Checkpoint: 2026-11-21, [ADR-010](../DECISIONS.md).

`ferriton-architecture-values::port` supplies native Rust `BitsVector` range
metadata, `RegisterId`, `Register`, `Immediate`, `Endianness` and `RegisterSource`.
The value methods call no Python or original code. They compose the verified
`ArmOperandProperties` and reuse num-bigint for 512-bit range maxima. This
verification package still includes PyO3 and its JSON parser; a binding-free
target and CPU decoder/facade adoption remain the next integration. Existing
CPU Register wrappers and all six prior corpora remain intact.

`BitsVector` is range metadata, distinct from numeric `BitVector`. Setters retain
modifications made before errors, unsigned width subtraction and native max-value
shifts. `Register` preserves metadata, VAS names, overlap, ID-only equality/order,
formatting and independent copies. `RegisterSource` represents the native
CpuInterface metadata constructor, including INVALID bypassing lookup. Its
verification resolver uses the two verified CPU targets; it adds no engine
callback or common CPU state facade.

`Immediate` preserves its default one-bit range, size inference/truncation, all
eight explicit sizes, inherited state, equality and wrapped-hash less-than.
Less-than is explicit because hash collisions need not agree with value equality.
Floating construction reproduces native double/single/half encodings and endian
swaps exactly. The original small half conversion is ported with its truncation
and NaN rules, without a tolerance or an additional dependency.

## Recorded proof

The [native helper](../oracle-native/cpu_probe/architecture_values.cpp) directly
constructs, copies, assigns, mutates, formats and compares the pinned C++ classes.
Its module embeds ten source/header fingerprints. The
[adapter](../reference/architecture_values.py) validates requests and serializes
observations without implementing value behavior.
[Oracle provenance](../semantics-planning/architecture-values-oracle.json) records
the helper source/module, exact pyd and linked DLL hashes. The helper DLL matches
the pinned triton-507-build DLL byte for byte.

The [generator](record_inputs.py) ran **1,826 explicit workloads twice each before
the port**. With **223 recorder boundaries/regex traps**, the corpus has **2,049
cases** observing **22,867 native operations**. It covers all 512 range widths;
invalid setter states/error precedence; all **997 AArch64** and **21 ARM32**
register specifications plus INVALID and foreign-ID errors; custom metadata,
overlap, Unicode/NUL names, inherited properties and copies; integer size and
boundary combinations; and **4,585 floating constructor calls** including errors,
raw patterns, subnormals, ties, infinities, NaNs and both endian encodings.
The adapter regex reads fixed source mapping tables; it is not a runtime regex API.

**2,767 native error observations** cover **14 distinct messages**: four range
checks, two CPU lookups, six property checks and two immediate checks. The
[validator](validate_checkpoint.py) derives expected range/immediate/property
messages from original throw sites and audits the observations. Gate sees a
catching Python adapter, so its zero throw-site count is not native error
coverage. JSONL must be split on LF: generated Unicode traps include characters
that Python splitlines() would incorrectly treat as record boundaries.

[Original test capture](original-test-capture.json) runs **30 unchanged test
method bodies**, observing **39 calls** (13 distinct requests included in the
workloads). Immediate tests keep native objects with an AArch64 context fixture;
constructor results are checked against the adapter. BitsVector accessor tests
use explicit native ranges matching the original fixtures. Original test sources
are unchanged and fingerprinted. This is not the complete Triton test suite.

## Results

- [Gate](gate-result.json): **12/12**; [diff](diff-result.json): **2,049/2,049**.
- Five Rust tests include full corpus replay, invalid retained ranges, native
  floating rules, metadata identity/copies and INVALID resolver bypass.
- **53/53 workspace tests**, formatting, locked clippy with -D warnings and
  locked release build pass. [workspace-checks.json](workspace-checks.json) links logs.
- [Full-corpus shadow](shadow-result.json) passes old/shadow/new/original-kill-switch
  modes: **2,049 comparisons, zero mismatches**. The verification API remains
  scenario(str) -> str.
- [Benchmark](bench-result.json): **160,212 ns original versus 102,543 ns Rust**,
  **1.56x**, in the tool's faster/ship category. These are JSON/Python/native
  scenarios with bridge cost, not raw C++ value-operation timings.

[validation.json](validation.json) audits **64 unchanged prior artifacts**,
including six corpora, implementations, bindings, CPU core targets and the exact
oracle pyd. Cargo.toml/Cargo.lock add one local package. Removing its lock entry
reconstructs the exact prior lockfile hash: no registry package changed. The
original remains clean at 0ff0315021c416995e169334b25eb84f818caaeb; all **39**
tracked source/test hashes match. No prior implementation, generated binding,
recording, known-difference exception or float tolerance changed. The new
bridge's generated files remain intact. Gate's crate-local lockfile warning
does not override the locked workspace build.

## Repeat validation

From the Ferriton root, use the patched sibling CLI for configured C++ size sources:

```powershell
& ..\rust-anything\target\debug\rust-anything.exe gate rust/architecture-values-unit --json
python rust/architecture-values-unit/check_shadow.py
python rust/architecture-values-unit/validate_checkpoint.py --run-workspace
```

To intentionally refresh workloads, run capture_original_tests.py, then
record_inputs.py --check, then rust-anything record with this unit's inputs.jsonl.
Do not replace recordings to hide differences. The native helper build target is
_architecture_values_oracle in the existing CPU-probe CMake project. Its sources
remain outside the original checkout. [PORT_MAP.md](../PORT_MAP.md) was regenerated;
map --check passes for seven adapters, not the full C++ dependency closure.

## Limits and next step

The temporary parser uses Python stdlib JSON to retain duplicate keys, integer
-0 and ignored-field behavior. Names cover valid UTF-8 including NUL; arbitrary
invalid UTF-8 native bytes and literal Python requests with unpaired surrogates
are outside the generated String bridge. Floating encodings match the current
Windows native build; additional release targets need validation.

Next, expose these values through a binding-free target and verify their metadata
boundary with both CPUs while retaining existing wrappers. Typed CPU facade and
decoder adoption must avoid crate cycles. AST-bearing MemoryAccess, instruction
effects/expression lists, graph references, callback reentry and ARM execution
remain in the coupled core/engine plan. Solver/LLVM capabilities remain separate
choices. Finite cases do not prove all inputs. Capstone remains Rust 5.0.6 versus
oracle 5.0.7.
