# LLVM module dependencies and source contracts

Planning research, 2026-11-27, for the [complete module proposal](../llvm-plan.md).
The original revision is `0ff0315021c416995e169334b25eb84f818caaeb`.
[Source inventory](../llvm-planning/source-inventory.json) records hashes,
method locations and the complete conversion dispatch inventory.

## Backend and binding candidates

Use a matching LLVM release for the original C++ reference and Rust. LLVM
IR printing and O3 results are version-dependent, so an arbitrary installed
Clang/libclang is not sufficient. LLVM 20.1.8 has an official Windows x64
MSVC full SDK; the source pin includes LLVM >=20 branches for intrinsic
declarations and opaque memory pointers. The project's Windows CI currently
disables LLVM, so that workflow is not evidence this configuration builds.

The [official release](https://github.com/llvm/llvm-project/releases/tag/llvmorg-20.1.8)
publishes `clang+llvm-20.1.8-x86_64-pc-windows-msvc.tar.xz`, 939,541,912 bytes,
SHA-256 `f229769f11d6a6edc8ada599c0cda964b7dee6ab1a08c6cf9dd7f513e85b107f`.
Verify the download against this digest and inspect SDK/CRT/link contents
before committing dependency/build decisions. Store builds separately from
the retained non-LLVM and Solver-enabled oracles. No SDK was downloaded and
no LLVM link/build was attempted during this planning checkpoint.

[Inkwell 0.11.0 registry metadata](https://crates.io/api/v1/crates/inkwell/0.11.0)
declares Apache-2.0 and the `llvm20-1-prefer-static` feature, which selects
`llvm-sys-201/prefer-static`. The package checksum and SDK release metadata
are retained in [dependency-candidates.json](../llvm-planning/dependency-candidates.json).
Disable default target-all features unless actual binding use requires a
target; the native conversion/optimization code has no target machine.
Inkwell supplies typed LLVM context/module/value ownership, builders,
intrinsics and inspection. It is a partial rather than complete fit until
the target-independent pipeline and all reverse inspections are verified.

The [Inkwell module source](https://github.com/TheDan64/inkwell/blob/0.11.0/src/module.rs)
shows `run_passes` requiring `&TargetMachine`.
The [LLVM 20.1.8 C API implementation](https://github.com/llvm/llvm-project/blob/llvmorg-20.1.8/llvm/lib/Passes/PassBuilderBindings.cpp)
accepts a nullable target-machine pointer, constructs PassBuilder and parses
the requested pipeline. A small isolated wrapper around `LLVMRunPasses`
with a null machine and `default<O3>` is the candidate for matching the
original `PassBuilder()` / `buildPerModuleDefaultPipeline(O3)`.
[Inkwell pass options](https://github.com/TheDan64/inkwell/blob/0.11.0/src/passes.rs)
expose verifier/options configuration. Verify equivalent options and actual
IR against the C++ reference rather than assume string equality of pipeline
names proves equivalence. If direct FFI is required, keep `unsafe` minimal,
isolate it and explain pointer validity/lifetimes with `// SAFETY:` comments.
Do not introduce a host target machine merely to satisfy a safe API.

## Source behaviors requiring characterization

- Forward variables are sorted by symbolic-variable ID and keyed by node
  identity. Converter instances retain a module and variable map across
  conversions; the export facade constructs a fresh instance each call.
- Forward symbolic arguments are restricted to 8/16/32/64/128 bits. Constants
  can reach 512 bits, but the fixed native limb-array initialization needs
  isolated probes for non-64-aligned widths above 64. Do not invent outputs
  for reads of uninitialized native storage.
- The code executes O3 only despite an O3/Oz comment. Forward rotations can
  emit shifts by the full width; LLVM poison semantics and unsupported reverse
  values cannot be replaced with a mathematically corrected simplifier.
- Reverse constants call `APInt::getLimitedValue()`, which saturates values
  beyond uint64, including wide negative bit patterns. Logical instructions
  become a combination of logical nodes and bitvector ITEs. Preserve exact
  graph shape, not just numerical equivalence.
- Reverse fshl is reconstructed using the original shift/subtract expression
  without the modulus stated by its comment. Unknown calls, LOAD and PHI
  become name-keyed variables. Other unsupported instructions raise errors.
- Reverse Context mode allocates new variables; AST-context-only mode resolves
  existing variables. A persistent name cache is shared by repeated calls.
  Direct module conversion inspects only the entry-block terminator.
- Context checks lifting-engine availability before LLVM build capability.
  `simplify(node, usingSolver, usingLLVM)` selects Solver first, LLVM second,
  symbolic callbacks last. The LLVM route does not require symbolic callbacks.
- The original Python tests are feature-gated and insufficient for direct
  converter/value/stream contracts. Use native probes and actual ARM consumers
  in addition to the module-level rust-anything observation adapter.

The current [18-case witness](../llvm-planning/native-disabled-smoke.json)
confirms only disabled-LLVM guards/dispatch and repeatability. Enabled backend
behavior, binding/build compatibility, full error reachability and production
implementation remain work for the approved module, not established results.
