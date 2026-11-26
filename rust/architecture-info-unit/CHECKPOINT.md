# ARM architecture inspection and patch preparation

ARM architecture inspection and patch preparation are complete under ADR-133
and `codex-architecture-info-2026-11-26`. Owner/scoped APIs expose runtime
architecture validity, endianness, sizes, register/parent inventories, ID/value
classification, parent resolution and raw NOP construction. The binding-free
example selects AArch64, ARM and Thumb at runtime, executes a prepared NOP,
preserves input 37 and advances PC by four, four and two bytes respectively.

All 11,795 new native cases match; gate passes 12/12 and four shadow modes
have zero mismatches. All 78 retained native/Rust corpora freshly match
311,394 cases. The same final build matches 323,189 cases across
79 adapters, bound to source, recording and DLL hashes before and after
replay. All 9 affected gates, workspace fmt/check, warnings-denied Clippy,
1,280 tests and debug/release builds pass. Eight new public tests include
12 independent execution workloads; native audits add
34,706 independent invariant/arithmetic checks.

The complete fixture measures 135.323 us native versus
3.744 us Rust (36.15x), including owner setup, queries,
JSON, caller work and bridge. This does not measure isolated API or application speed.

Unconfigured queries retain native zero/false defaults and distinct guards.
Register count is the native global ID bound, not inventory length. Value-parent
lookup honors the supplied parent ID; classification uses only the supplied ID.
Inventories are owned Rust snapshots sorted by ID under the retained membership
boundary; native unordered-map and pointer-set iteration order is not promised.
The raw NOP factory leaves Thumb IT decoder state intact.

Prior artifacts, recordings, generated bindings and native source pins remain
intact. No new production dependency, tolerance, known difference, activation
or historical gate waiver is introduced. Whole-library migration remains
incomplete; instruction-form, lifecycle/alias, solver/LLVM, DOT and release-target
boundaries remain. This capability claim is complete; no capability is claimed.
Continue with one coherent capability under ADR-112.

Implementation: [architecture_info.rs](../arm-context-core/src/architecture_info.rs)
adds owner/scoped public metadata and factory methods. The private CPU facade
reuses its already verified metadata inventories. Existing `gpr_bit_size` and
numeric/named register lookup now preserve their native unconfigured behavior.
The public API retains the existing Result signature of `gpr_bit_size`.

Finite native coverage includes all global IDs 0..1436 plus two outside that
range, unconfigured/AArch64/ARM/Thumb owners, direct/scoped entry, caller-supplied
parent metadata, inventories, raw constructor defaults, four input values,
NOP processing and direct architecture/Thumb switches. Public Rust tests add
owned snapshot independence, flag/register partition, alias resolution,
callback-free metadata, scoped execution and active IT decoder preservation.
Arbitrary invalid enum casts, native pointer identities/order and replacing a
suspended CPU from its callback remain outside the existing boundaries.

The original Python binding omits numeric predicates and the NOP factory.
A separate C++ observer calls the exact pinned methods. Its NOP byte result
uses the same public Instruction constructor as the original raw constants;
no decoder is substituted for the factory. Original source is unchanged.
Every native recording was repeated twice before implementation. No expected
case was edited. A separate six-name native guard supplement and the public
unconfigured test cover named lookup errors, including an embedded NUL input.
This supplement checks the unconfigured guard only, not configured Python NUL
conversion. Entry before-images detach historical staging hardlinks.
Replay receipts bind every retained adapter to the same source/recording/DLL
fingerprint and verify that fingerprint again after replay.

[Plan](../architecture-info-plan.md) |
[Contracts](../research/architecture-info-contracts.md) |
[Validation](../architecture-info-integration/validation.json) |
[Gate](../architecture-info-integration/gate.json) |
[Diff](../architecture-info-integration/diff.json) |
[Coverage](../architecture-info-integration/coverage.json) |
[Final replay](../architecture-info-integration/final-rust-replay.json) |
[Affected gates](../architecture-info-integration/affected-gates.json) |
[Shadows](../architecture-info-integration/shadows.json) |
[Preservation](../architecture-info-integration/preservation.json) |
[Measured map](../architecture-info-integration/PORT_MAP.md) |
[Public tests](../arm-context-core/tests/architecture_info.rs).

Run the binding-free example:

```powershell
cargo run -p ferriton-arm-context-core --example architecture_info --locked --offline
```

Reproduce the complete milestone:

```powershell
$infoPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
$env:PYTHONUTF8 = '1'
& $infoPython rust/architecture-info-unit/verify.py
```

Use `--phase replays` to resume the source-bound corpus workers. Source,
recording or DLL changes invalidate their earlier per-unit receipts.
