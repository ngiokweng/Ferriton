# TaintEngine copy native planning checkpoint

ADR-050 characterizes ARM32/AArch64 copy construction, assignment and borrowed
dependencies after the ADR-049 direct taint implementation. All 180 scenarios
run ten times identically. Each pass produces 1,500 observation rows and
13,564 independent assertions; 25 malformed inputs also repeat identically.
All 27 retained adapters freshly match 32,708 native cases and 32,708 Rust
cases. [Proposed single unit](../taint-engine-copy-plan.md) |
[Validation](validation.json)

The native observer calls the pinned Triton DLL. Its read-only subclass
exposes protected set IDs without changing native layout or accessing private
fields. Public register pointers distinguish the borrowed source CPU used by
copy construction from the destination CPU retained by assignment. The tests
also observe shared source modes, the adopted source symbolic registry,
independent sets, unchanged physical CPUs and current versus retained byte
expression flags in bitvector/aligned/array modes.
[Observer](native/observe.cpp) | [Corpus](corpus.py) |
[Frozen inputs](inputs.jsonl) | [Observations](observations.jsonl)

Reproduce from the Ferriton root:

```powershell
$taskCmake = 'C:/Program Files (x86)/Microsoft Visual Studio/18/BuildTools/Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin/cmake.exe'
& $taskCmake -S rust/taint-engine-copy-planning/native -B rust/taint-engine-copy-planning/native-build
& $taskCmake --build rust/taint-engine-copy-planning/native-build --config Release --parallel
python rust/taint-engine-copy-planning/verify.py
```

The verifier checks the pinned checkout, native DLL, source inventory, all 39
source-lock entries and the existing-file baseline. All 1,733 prior artifacts
outside the four documentation paths retain their hashes; exact before-images
of those four paths are under `before/`. New evidence is frozen and subsequent
runs fail if it changes. Native results are asserted separately from their
ten-run equality check. Existing native and Rust adapters run in isolated
subprocesses to preserve module/oracle selection.
[Baseline](baseline.json) | [Verifier](verify.py) |
[Source inventory](source-inventory.json) | [Analyzer](analysis.json)

This checkpoint has no new Rust port, bridge, gate or benchmark. Implementation
approval is pending. Borrowed native CPU and symbolic owners remain alive
through all fixture operations; dangling-pointer behavior is excluded.
