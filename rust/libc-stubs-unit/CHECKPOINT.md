# Complete ARM libc-stubs module checkpoint

The complete ARM libc-stubs module is delivered under ADR-139 and
`codex-libc-stubs-2026-11-26`. The binding-free ARM Context library exposes the
entire original AArch64 libc guest image (79,935
bytes), all 79 symbols in native name order, wrapping
symbol relocation and independent mutable `StubImage` snapshots. Source/image
provenance and the upstream license accompany the embedded guest asset.
The native ARM32 namespace has no libc stub; x86 remains outside ADR-001.

All 958 new native cases match, including every guest byte
and every symbol; gate passes 12/12
and four shadow modes have zero mismatches.
All 83 retained native/Rust corpora freshly
match 337,233 cases. The same final build matches
338,191 cases across 84 adapters, with source,
embedded data, recording and DLL hashes checked before and after replay.
All 4 affected gates, workspace fmt/check,
warnings-denied Clippy, 1,333
tests and debug/release builds pass. Six public tests, a binding-free strlen
example, 192 native guest-call observations
and 81,855 independent data/result checks validate
the complete data contract and declared caller domain.

The eight executed guest routines are abs, atoi, ffs, memcpy, memset, strcmp,
strlen and toupper. Loading the real image and executing strlen(Ferriton)
returns 8 through the existing memory and instruction engines. Exact native
atoi sign extension and ffs's concrete result dependence are preserved.
All 79 symbol entries and the complete image are available; finite execution
cases do not establish every input to every libc routine.

The complete-fixture benchmark is 1.112 ms native
versus 2.130 ms Rust (0.52x). Rust is
1.92x slower for this measured workload.
It includes a fresh full-image load, execution, state observations, JSON and
the bridge; it does not measure isolated static lookup APIs or application
performance. This migration is delivered with that limitation recorded and
does not activate a source-language replacement.

Earlier work, historical recordings, generated bindings, receipts and native
source pins remain intact. An initial observer's absent Python count method
was corrected before Rust implementation; the initial source/recording remain
archived. A native tail-slice supplement covers the entire large image and
preserves every prior valid recorded byte as an exact prefix. No tolerance,
known difference, normalization, production dependency or gate waiver is added.
Existing instruction-form, lifecycle/alias, solver/LLVM, DOT-equivalence and
release-target boundaries remain; whole-library migration is incomplete.
This complete-module claim is closed; no next module is claimed.


[Module inventory](../libc-stubs-plan.md) |
[Contracts](../research/libc-stubs-contracts.md) |
[Validation](../libc-stubs-integration/validation.json) |
[Diff](../libc-stubs-integration/diff.json) |
[Gate](../libc-stubs-integration/gate.json) |
[Affected gates](../libc-stubs-integration/affected-gates.json) |
[Final replay](../libc-stubs-integration/final-rust-replay.json) |
[Shadows](../libc-stubs-integration/shadows.json) |
[Coverage](../libc-stubs-integration/coverage.json) |
[Benchmark](../libc-stubs-integration/bench.json) |
[Measured map](../libc-stubs-integration/PORT_MAP.md) |
[Public module](../arm-context-core/src/stubs.rs) |
[Public tests](../arm-context-core/tests/libc_stubs.rs).

Run the binding-free consumer:

```powershell
cargo run -p ferriton-arm-context-core --example libc_stubs --locked --offline
```

Reproduce the complete module integration milestone:

```powershell
$stubsPython = "$PWD/rust/context-lea-planning/native-build/python/cpython-3.14.6-windows-x86_64-none/python.exe"
$env:PYTHONUTF8 = '1'
& $stubsPython rust/libc-stubs-unit/verify.py
```

`--phase replays` resumes only unchanged source/data/recording/binary receipts.
The production dependency closure contains no Python or native Triton fallback.
