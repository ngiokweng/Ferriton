# ferriton-arm32

Rust library for Triton's ARM32 concrete CPU, register metadata, memory, exclusive tags, and stateful ARM/Thumb disassembly. The sibling Triton checkout stays the reference implementation.

```rust
use ferriton_arm32::port::Arm32Cpu;
use num_bigint::BigUint;

let mut cpu = Arm32Cpu::new();
let pc = cpu.program_counter();
cpu.set_concrete_register_value(pc, &BigUint::from(0x1001_u32))?;
assert!(cpu.is_thumb());
let decoded = cpu.disassemble(&[0x00, 0x20], Some(0x1000))?;
```

`port::Register` exposes IDs, names, widths, parents, mutability, and overlap. `port::Arm32Cpu` exposes concrete register/memory access, enumeration, mode selection, clear, exclusive tags, and disassembly. Decoding takes mutable CPU state because Thumb IT state persists across calls. Returned instruction/operand JSON preserves Triton's IDs and metadata, including native `subtracted` and memory `pc_relative` fields.

The temporary PyO3 `scenario` export and [shadow module](shadow/ferriton_arm32_shadow.py) support differential verification. Scenario transport represents the pinned Python wrapper's API, including missing-method errors for exclusive-tag requests; native exclusive-tag operations are available through the Rust CPU API and checked against the C++ probe. Python does not expose subtraction or PC-relative getters, so those fields have a separate native recording.

## Verification checkpoint: 2026-11-21

- `rust-anything diff`: **802/802**, no known-difference exceptions.
- `rust-anything gate`: **12/12 checks passed**, including formatting, clippy with warnings denied, tests, build, API, behavior, and zero unsafe Rust uses in the port. The configured source-size comparison is 1,078 Rust lines versus 2,082 C++ lines.
- Nine Rust tests pass. One replays all recorded Python scenarios; another compares eight [native recordings](native-cases.json). The workspace's seven existing AArch64 tests also pass.
- `rust-anything bench`, including JSON transport and the Python bridge: original **390,850 ns/scenario**, Rust **352,917 ns/scenario**, **1.11x** speedup. This measures the recorded scenario mix, not raw disassembler throughput.
- Shadow `old`, `shadow`, and `new` mode smoke checks pass; shadow comparison reports zero mismatches.

[record_inputs.py](record_inputs.py) extracts byte encodings from Triton's ARM32 test fixtures and adds all 21 register rows, every pair of register overlaps, 210 IT condition/mask combinations, 10,240 seeded random words across ARM/Thumb, PC mode transitions, reset, callbacks, memory wrapping, legal/illegal widths, overflow, malformed hex, and decode failures. Its 591 workload scenarios contain 18,232 decode operations; the recorder adds generated boundary inputs. [record_native.py](record_native.py) records each native case twice and runs the existing native CPU/exclusive-tag assertions.

The oracle remains Triton commit `0ff0315021c416995e169334b25eb84f818caaeb`, loaded only from `rust/oracle-native/triton.pyd`; all 13 tracked source fingerprints match [source-lock.json](../source-lock.json). Register/instruction tables come from [generate_arm32_specs.py](../generate_arm32_specs.py), not recorded outputs.

## Repeat the checks

Run from the Ferriton root. The sibling rust-anything checkout supports `size_sources`, which selects the actual C++ implementation files rather than the thin Python adapter for the size check. Cargo uses the lockfile at the workspace root.

```powershell
python rust/arm32-unit/record_inputs.py
cargo run --locked --manifest-path ../rust-anything/Cargo.toml -- record rust/arm32-unit --inputs rust/arm32-unit/inputs.jsonl
cargo run --locked --manifest-path ../rust-anything/Cargo.toml -- gate rust/arm32-unit
cargo test --workspace
```

Rebuild the native probe before `python rust/arm32-unit/record_native.py`; the [oracle build script](../oracle-native/build.ps1) includes that target. Keep the recordings for ordinary verification; re-record when the original changes.

## Limits and remaining work

Rust's pinned Capstone is 5.0.6; the oracle uses 5.0.7. All recorded inputs match, but the corpus is finite. [ARM32 research](../research/arm32.md) documents source quirks and the native copy-constructor undefined-behavior hazard; this crate does not offer that native copy-construction API. Instruction execution semantics and symbolic execution are not part of this CPU/disassembler checkpoint; remaining scope is tracked in [MAP.md](../MAP.md).

## Shared-property integration checkpoint: 2026-11-21

The decoder now uses `ferriton_arm_operands_core::ArmOperandProperties` for register/memory-index shifts and subtraction, plus immediate defaults and subtraction. RRX remains 1; register shifts remain independent of immediate shifts; RRX_REG retains its original error. The core target compiles the verified shared implementation without its generated Python module entry point. The public JSON shape is unchanged.

All **802/802** retained scenarios and **8 native recordings** match, gate passes **12/12**, and **11 Rust tests** pass. The new adapter benchmark measures original **625,104 ns/scenario**, Rust **568,618 ns/scenario**, **1.099x**. The CLI treats 0.9x through below 1.1x as a timing tie; this is not strong evidence of a performance improvement. All shadow modes and the per-unit kill switch pass the complete corpus with zero mismatches. See [integration validation](../decoder-properties/README.md).
