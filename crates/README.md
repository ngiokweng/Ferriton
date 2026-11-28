# Implementation crates

The repository root is the public `ferriton` crate. Its re-exports provide one
dependency for applications. These internal crates retain their package names
and type identities so existing Rust callers can keep using core types.

| Directory | Responsibility |
| --- | --- |
| `aarch64` | AArch64 register state and instruction decoding |
| `arm32` | ARM32/Thumb register state and instruction decoding |
| `architecture` | Register, immediate, memory and decoder value types |
| `operands` | ARM shift, extension and vector properties |
| `cpu` | Architecture-neutral concrete CPU interface |
| `numeric` | Fixed-width bitvector arithmetic |
| `modes` | Execution and symbolic engine options |
| `variables` | Symbolic variable metadata |
| `ast` | ASTs, symbolic expressions, paths, memory and taint engines |
| `context` | Execution, callbacks and integrated analysis APIs |
| `solver` | Solver queries, models and native AST interoperability |
| `synthesis` | Expression synthesis and oracle tables |
| `llvm` | LLVM expression conversion and optimization |

Every crate owns its implementation in `src/`. Focused integration tests are
grouped under `tests/functional/` and compiled through `tests/functional.rs`.
User examples live at the repository root. Native dependencies are documented in
[`docs/backends.md`](../docs/backends.md).
