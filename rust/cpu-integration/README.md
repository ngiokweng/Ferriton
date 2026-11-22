# Plain ARM CPU library integration

Checkpoint: 2026-11-21, [ADR-009](../DECISIONS.md).

[ferriton-aarch64-core](../aarch64-core/README.md) and
[ferriton-arm32-core](../arm32-core/README.md) compile the existing verified CPU
implementation files directly, following `ferriton-arm-operands-core`. A Rust
consumer can now link both CPUs without duplicate generated `PyInit__native`
symbols. No CPU implementation or generated binding changed. Both retain their
distinct Register wrappers and existing JSON disassembly/scenario APIs.

The [dependency audit](dependency-audit.json), including build/dev dependencies,
finds no PyO3, verification-bridge crate or original Triton runtime in either
target's dependency closure. Capstone remains a C dependency. The
[release example](../aarch64-core/examples/both_cpus.rs) linked both CPUs and ran
from an empty temporary directory with PYTHONPATH/PYTHONHOME removed, producing:

```text
AArch64 x0=64: nop; ARM32 r0=32: nop; Thumb: nop
```

## Validation

| Unit | Recorded diff | Gate | Original ns/scenario | Rust ns/scenario | Speedup |
| --- | ---: | ---: | ---: | ---: | ---: |
| AArch64 | 201/201 | 12/12 | 711,607 | 419,124 | 1.70x |
| ARM32 | 802/802 | 12/12 | 406,453 | 350,913 | 1.16x |
| Shared ARM properties | 1,815/1,815 | 12/12 | 55,286 | 17,468 | 3.17x |

All three speedups fall in the tool's faster/ship category. The samples measure
the existing JSON/Python/native verification scenarios, including bridge cost.
They do not measure direct CPU primitives or before/after integration speed.
See the individual `bench-*.json`, `diff-*.json` and `gate-*.json` reports here.

All **48** workspace Rust tests pass, including five new external consumer tests.
These replay all **1,003** CPU scenarios through the plain targets and all eight
native ARM32 cases, plus public register/error, wrapping-memory/exclusive-tag
and interleaved ARM/Thumb/AArch64 decoder checks. Locked workspace clippy with
`-D warnings`, formatting, release build and the release consumer build/run pass.
[workspace-checks.json](workspace-checks.json) links the logs.

Full-corpus old/shadow/new/original-kill-switch checks pass for all three
characterization bridges: **2,818** shadow comparisons, zero mismatches, 12
unit/mode checks. Existing generated shadows were reused. The eight native ARM32
probes were each run twice and match the retained native recordings; the basic
native CPU probe also exits successfully. See [shadow-result.json](shadow-result.json)
and [native-probes.json](native-probes.json).

All **61** retained artifact hashes match the [baseline](baseline.json), including
all **six** corpora, CPU mappings, implementations, generated bindings, bridge
configurations, adapters and exact oracle pyd. Cargo.toml and Cargo.lock add only
the two local packages: removing their two lockfile entries reconstructs the
exact prior lockfile hash, proving no registry package changed. The pinned
original remains clean at `0ff0315021c416995e169334b25eb84f818caaeb`; all **29**
tracked source fingerprints match. No recording, known difference or float
tolerance changed. [validation.json](validation.json) records the complete audit.

## Repeat the checks

From the Ferriton root, use the patched sibling rust-anything executable so gate
uses the configured native C++ size sources. To refresh the gate/diff/benchmark
reports in this checkpoint:

```powershell
$cpuTool = '..\rust-anything\target\debug\rust-anything.exe'
foreach ($unit in @('aarch64', 'arm32', 'arm-operands')) {
    foreach ($step in @('gate', 'diff', 'bench')) {
        & $cpuTool $step "rust/$unit-unit" --json |
            Set-Content -Encoding utf8 "rust/cpu-integration/$step-$unit.json"
        if ($LASTEXITCODE -ne 0) { throw "$step failed for $unit" }
    }
}
python rust/cpu-integration/validate_checkpoint.py --run-workspace --run-shadows
cargo run -p ferriton-aarch64-core --example both_cpus --release --locked
```

The validator also checks original provenance, baseline retention, the dependency
closure and exact native probe outputs. Run it without flags to audit saved
workspace/shadow/gate/diff evidence. [PORT_MAP.md](../PORT_MAP.md) was regenerated;
the adapter map's `--check` reports no upstream changes. Its six units do not
represent the full C++ execution dependency closure.

## Remaining work and limits

This checkpoint exposes the existing concrete CPUs as plain Rust libraries.
Shared range/register/immediate types need their own native characterizations
before a common typed facade. AST-backed operands/instruction data, expression
graphs, engines, callbacks and ARM instruction execution remain in the approved
plan. Solver/LLVM capability decisions remain separate.

Validation covers the current Windows host. Rust uses Capstone 5.0.6 while the
oracle uses 5.0.7; finite corpora establish tested behavior only. Gate's local
lockfile warning does not override the authoritative locked workspace build.
Its zero adapter-level throw-site count does not imply zero native errors;
error observations remain in the retained cases and integration tests.
