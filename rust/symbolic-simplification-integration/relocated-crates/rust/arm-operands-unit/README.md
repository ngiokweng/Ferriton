# ferriton-arm-operands

Rust library for Triton's shared ARM32/AArch64 `ArmOperandProperties` value type. The sibling Triton checkout remains the reference implementation; the Rust type calls no original C++ code.

```rust
use ferriton_arm_operands::port::ArmOperandProperties;

let mut operand = ArmOperandProperties::new();
operand.set_extend_type(1)?; // Triton UXTB
operand.set_extended_size(64)?;
assert_eq!(operand.get_extend_size(), 56);
operand.set_shift_immediate(3);
operand.set_shift_register(1285);
let copied = operand; // Every field is preserved by Copy/Clone.
assert_eq!(copied.get_shift_immediate(), 3);
```

The API includes constructor/default, Copy/Clone, all ten original getters, and separate setters for shift type, immediate shift value, register shift value, extension type/size, VAS, vector index, and subtraction. Enum IDs remain Triton's IDs. The three `*_LAST_ITEM` constants mark the first rejected enum value. Mutators that can fail return `Result<(), String>` with the exact C++ exception message.

The source's behavior is preserved, including `1Q` returning a VAS size of **8 bytes**, independent immediate/register shift storage, vector index default -1, and extension setters that **mutate the stored size before throwing**. See [research](../research/arm-operands.md) for error ordering and unsigned-wrap details.

## Verification checkpoint: 2026-11-21

- `rust-anything diff`: **1,815/1,815** recorded scenarios match, without known-difference exceptions. The corpus observes **15,103 operations** and all **six distinct native error messages**, including state after each error.
- **1,604 explicit workload scenarios** were run twice against the original before recording. Coverage includes every enum value, destination sizes 0..131 and u32 boundaries, independent shifts, i32 vector-index boundaries, copy/assignment/reset, 150 seeded 40-operation sequences, and malformed requests. The recorder adds 211 boundary scenarios.
- `rust-anything gate`: **12/12 checks passed**; 391 Rust code lines versus 155 lines in the configured C++ implementation. Eight Rust tests include complete recorded-corpus replay. No unsafe Rust is used.
- Workspace regression: **24/24 Rust tests** and clippy with warnings denied pass. Existing AArch64 and ARM32 differential corpora still match **201/201** and **802/802**.
- Full-corpus shadow checks pass in `old`, `shadow`, and `new` modes. `shadow` compared 1,815 calls with **zero mismatches**. The per-unit original-mode kill switch also passes.
- Benchmark including Python/native calls and JSON transport: original **48,324 ns/scenario**, Rust **17,098 ns/scenario**, **2.83x**. The CLI verdict is to ship. This compares the verification adapters and includes their different marshalling costs; it does **not** establish a 2.83x speedup for native C++ property operations.

[validation.json](validation.json), [bench-result.json](bench-result.json), and [shadow-result.json](shadow-result.json) preserve the measured checkpoint. The gate's automatic error-source scanner sees the Python adapter's caught errors, rather than C++ throw sites; the validation file separately lists observations of all six native errors. Cargo's reproducibility lockfile is at the workspace root, despite the gate's crate-local lockfile warning.

## Oracle and repeatable checks

The reference is Triton commit `0ff0315021c416995e169334b25eb84f818caaeb`. [The native test helper](../oracle-native/cpu_probe/operand_properties.cpp) links the existing pinned triton.lib/DLL and only marshals calls to the original class. Its embedded source/header/enum hashes are checked against [source-lock.json](../source-lock.json). The temporary [Python adapter](../reference/arm_operands.py), PyO3 `scenario` export, and generated [shadow module](shadow/ferriton_arm_operands_shadow.py) provide characterization transport. Production Rust property methods have no oracle dependency.

Run from the Ferriton root using the patched sibling rust-anything checkout, which supports C++ `size_sources`:

```powershell
# Only when the original or native helper needs rebuilding:
.\rust\oracle-native\build.ps1
python rust/arm-operands-unit/record_inputs.py
& ..\rust-anything\target\debug\rust-anything.exe record rust/arm-operands-unit --inputs rust/arm-operands-unit/inputs.jsonl

# Ordinary verification retains the original recordings:
& ..\rust-anything\target\debug\rust-anything.exe gate rust/arm-operands-unit --json
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

The test adapter restricts enum casts to 0..15 and register IDs to 0..1305 to avoid undefined C++ enum casts; the public Rust setters accept u32 and enforce the original enum bounds. Both CPU decoder crates now adopt this implementation through the binding-free [core target](../arm-operands-core/README.md). The later [decoder integration checkpoint](../decoder-properties/README.md) retains all 1,815 cases and passes gate 12/12. Instruction execution still needs a scope decision about symbolic/taint engines; it is not implemented by this value type.
