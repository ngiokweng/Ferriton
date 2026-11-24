# ARM symbolic memory expression removal

`SymbolicRegistry::remove_memory_expression` removes a memory expression
by registered ID and clears byte mappings at the handle's current origin.
It shares the byte erasure step with ordinary concretization. A retained
AST can still evaluate through the removed expression. In array mode,
the current array root and aligned cache are preserved, so a fresh array
read can still return the prior value after the byte mapping is gone.

The production API lives in the binding-free AST core. The PyO3
`scenario` adapter exists for comparison with the pinned Triton observer.
It covers repeated removal, stale IDs, altered origins, wrapped address
ranges and the difference between removal and explicit concretization.
See the [native contract](../symbolic-memory-removal-plan.md) for the
approved scope and [validation.json](validation.json) for the results.

The new adapter matches 246/246 recorded cases. All 22 retained adapters
match 30,817/30,817 cases after rebuilding. Fifteen gates pass all twelve
checks. Four shadow modes replay the new corpus, with zero mismatches
across the 246 shadow comparisons. The workspace passes formatting,
checking, Clippy, all 553 tests and the locked release build.

Across the 24 frozen native fixtures, the adapter benchmark measures
160.3 µs with Triton and 61.7 µs with Rust per case, a 2.60× speedup.
The full 246-case CLI benchmark measures 18.0 µs and 7.8 µs respectively,
a 2.29× speedup. Both measurements include observation transport.

The gate counts both parts of the original adapter, the Python transport
and the C++ scenario observer. The stock CLI counted only Python. The
source build identified in the validation report supports the two source
files and applies the same size limit.

From the workspace root, rebuild the pinned observer using the
[native checkpoint instructions](../symbolic-memory-removal-planning/README.md),
then run the implementation verifier:

```powershell
python rust/symbolic-memory-removal-unit/verify.py
```

The verifier checks all frozen observations, the four shadow modes, the
existing adapter corpus and the locked workspace. The CLI benchmark
includes invalid requests from the recording. A second benchmark times
the 24 frozen native scenarios through both adapters.
