# Byte-backed symbolic memory native checkpoint

The new observer exercises SymbolicEngine byte memory through the pinned
Triton Python module, with fresh ARM32 or AArch64 state for each scenario.
It records the cases listed in the [implementation proposal](../symbolic-memory-plan.md).

| Evidence | Result |
| --- | ---: |
| Scenarios | 226, evenly split between ARM32 and AArch64 |
| Identical runs per scenario | 10 |
| Native operation observations per corpus run | 2,782 |
| Exact error messages | 6 distinct across 10 failures |
| Invalid transport requests | 7 |
| Original test methods | 2, twice on each architecture |
| Prior native replays | 1,835/1,835 |
| Prior artifacts with matching hashes | 127 |

The original methods are `TestSymbolic.test_bind_expr_to_memory` and
`TestSymbolic.test_bind_expr_to_multi_memory`. A test subclass substitutes
the ARM Context in `setUp` and inherits the unchanged method bodies.
The [validation report](validation.json) also pins the native binary,
source hashes and the 19 existing adapter ports.

Reproduce from the repository root with
`python rust/symbolic-memory-planning/verify.py`. The script verifies the
fixture and repeatability, runs independent contract assertions, and writes
[inputs](inputs.jsonl) and [native observations](observations.jsonl).
