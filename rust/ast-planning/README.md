# AST design evidence

Read [the concrete plan](../ast-plan.md) and [validation.json](validation.json).
This directory contains native design evidence; no new Rust port is completed.

From the Ferriton root, configure and build `native/` with CMake, setting
`TRITON_SOURCE` to the sibling pinned Triton checkout, `TRITON_BUILD` to
`rust/oracle-native/triton-507-build`, and `TRITON_CAPSTONE_INCLUDE` to
`rust/oracle-native/capstone-507-prefix/include`. Use `native-build` as the build
directory and the Release configuration. On this host CMake is installed under
Visual Studio's `Common7/IDE/CommonExtensions/Microsoft/CMake/CMake/bin`; it is
not on the default PATH. This reuses the existing library; it does not rebuild or
change the original. Then run:

```powershell
python rust/ast-planning/inspect_graph.py
```

The script checks the clean source pin, 39 retained source hashes and the
163-artifact pre-design [baseline](baseline.json); inventories 38 selected
source/test files; checks the Python module and native DLL hashes; and runs each
of the 10 Python scenarios, 16 native assertions and six native lifetime tests
twice. The source lifetime test initializes x86 contexts, unsupported by the
ARM-only Capstone oracle. CMake generates a local copy with exactly six
`ARCH_X86_64` to `ARCH_AARCH64` substitutions; the script verifies the complete
generated source against that exact transformation. No other test code changes.

[Python observations](python-observations.json) include post-failure graph state,
stale cache behavior, reference/copy/unroll sharing, weak variable tombstones,
mode-dependent shapes and three printers. [Native observations](native-observations.json)
add object identity, allocation release and expression-copy behavior unavailable
through the Python API. [The map](port-map.json) checks all eight existing adapters
with `--crates rust --check`; it does not map the unported C++ engine scope.

The [source inventory](source-inventory.json) fingerprints primary evidence, not
a semantic C++ dependency graph. Deep-anchor release, cycles, mixed contexts,
raw pointer-dependent iteration order and all-node-family coverage remain open.
The current files are planning observations, not `cases.jsonl`, Rust diff counts
or new gate results. Prior gates/tests/benchmarks remain in ADR-012's evidence.
