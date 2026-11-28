# R11–R13 delivery contracts

| Item | Delivered contract | Evidence |
| --- | --- | --- |
| R11 image and catalog | The original 79,935-byte AArch64 image and all 79 symbol offsets are unchanged. | Native image/catalog equality in `../libc-stubs-execution-integration/native-repeats.json`. |
| R11 execution | All 79 entry points execute real guest instructions through native Triton and the public Rust Context. 381 initialized scenarios contain 393 calls; every call returns within the stated bound. | 592 exact recorded cases, two native repeats, four shadow modes, 14/14 new gate. |
| R11 caller state | Stateful tokenizers, allocator reuse, compiler helpers, pointer slots, relocation and selected symbolic inputs retain caller state. Registers, selected memory, all changed image bytes, steps/faults and result AST observations are compared. | Input inventory, recording, execution consumer and checkpoint. Finite scenarios do not prove every possible input. |
| R12 simplify | Convert, simplify and reconstruct in the same safe Z3 context, eliminating duplicate context creation and AST translation. Query limits and fresh query/model contexts retain their original behavior. | Retained exact Solver corpus, direct public converter tests and warmed direct Rust SDK timing. |
| R12 bulk memory | Preserve the public ordered byte map, wrapping addresses, overlap, sparse/default-zero reads, defined-byte membership and existing symbolic-memory/array behavior. | New public consumer regression, retained affected gates, complete workspace tests. |
| R12 measurement | Run every complete known slow corpus against both immutable expected outputs before repeated alternating release timing; retain historical and baseline measurements. | `PERFORMANCE-r12-optimized-candidate.md` and `performance-validation-r12-optimized-candidate.json`; 11 rows, 17,805 cases and 35,610 exact replays. Direct Rust SDK timings remain separate from bridge timings. |
| R13 entry point | One `ferriton` dependency exposes all thirteen binding-free cores, retaining core type identity and forwarding independent default-off `z3`, `bitwuzla`, `llvm` features. | Facade source, external consumer and eight facade-driven backend combinations. |
| R13 distribution | A versioned source SDK physically contains each core's implementation and assets, versioned internal dependencies, aligned Capstone sources and required notices/licenses. | Builder, SDK manifest, per-file hashes and archive hash. No external local source path is required. |
| R13 installation | Extract outside the checkout, resolve all local sources inside the installation, execute AArch64/ARM32/Thumb symbolic/memory consumers and the shipped example, and compile enabled backends with `--locked`. | `sdk-installation.json`. The Rust application has no Python/Triton runtime dependency. |

The user's R13 selection is a Rust package and relocatable source SDK.
crates.io publication, the original Python object API and C++ ABI are not
part of that selection. Existing safe ownership, arbitrary-byte metadata,
finite instruction-form and Windows x64 validation boundaries remain in force.

This computer's clean `D:/Github/Triton` checkout is the old reference pin
`0ff0315021c416995e169334b25eb84f818caaeb`. Its rebuilt native binaries are new
artifacts, not the previous computer's binaries. Separately accepted R01 MOV
corrections remain in Rust and are not reverted to this old source revision.

The old rust-anything 5.0.1 strict receipts are retained. Its size heuristic
ignores the established native `size_sources` inventory, and its exception
heuristic misses exceptions caught inside JSON observers. Reviewed evidence
uses the same 3x+50 size threshold over the actual fingerprinted native sources
and live execution traces of the original raise sites with unchanged recorded
inputs and exact outputs. Every other gate check must pass unchanged. No case,
test floor, expected result, tolerance or known-difference waiver is weakened.
