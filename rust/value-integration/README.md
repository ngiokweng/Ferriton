# Binding-free values and typed CPU metadata

Checkpoint: 2026-11-21, [ADR-011](../DECISIONS.md).

The [shared value target](../architecture-values-core/README.md) compiles the
verified value implementation without its Python parser or characterization CPU
resolver. Both `Aarch64Cpu` and `Arm32Cpu` now implement its `RegisterSource`
trait directly from their source-derived metadata tables. Dependencies flow
from operand properties to values to CPUs; there is no cycle. Existing CPU
Register wrappers and JSON decoder/scenario APIs remain intact.

The [Rust consumer tests](../aarch64-core/tests/register_metadata.rs) check
**1,038 native recorded lookup observations**, including every **997 AArch64**
and **21 ARM32** register specification, INVALID construction, nine failing
lookups and both native error messages. They compare full metadata snapshots:
ID, parent, range, max value, mutability, name, formatting and ARM properties.
Additional tests distinguish direct INVALID lookup from constructor bypass,
reject foreign/unrecognized IDs, verify independent copies and retained CPU
state, and exercise range/float quirks through the plain value target.

## Verification

| Unit | Recorded diff | Gate | Original ns/scenario | Rust ns/scenario | Speedup |
| --- | ---: | ---: | ---: | ---: | ---: |
| AArch64 | 201/201 | 12/12 | 779,979 | 443,023 | 1.76x |
| ARM32 | 802/802 | 12/12 | 447,891 | 368,394 | 1.22x |
| Shared ARM properties | 1,815/1,815 | 12/12 | 51,342 | 18,005 | 2.85x |
| Shared architecture values | 2,049/2,049 | 12/12 | 172,085 | 105,776 | 1.63x |

All four samples meet the CLI's faster/ship category. They measure existing
JSON/Python/native verification scenarios with bridge cost, including the
unchanged verification resolver for values. They do not measure the new direct
Rust metadata boundary or an integration performance improvement. Individual
gate/diff/bench reports are saved beside this file.

All **57 workspace tests** pass, including four new native-consumer tests.
Formatting, locked clippy with `-D warnings`, locked release build and the
release example build pass. The example resolves all 1,018 CPU registers from
an empty temporary directory with Python environment settings removed:

```text
AArch64: 997 registers, x0:64 bv[63..0]; ARM32: 21 registers, r0:32 bv[31..0]; bv[511..0]; 0x100:16 bv[15..0]
```

The [dependency audit](dependency-audit.json) includes build/dev dependencies
and finds no PyO3, Python bridge or original runtime in the value or CPU targets.
The value target additionally depends on neither CPU nor Capstone. Capstone
remains a native C dependency of the CPUs. The [workspace report](workspace-checks.json)
links test/build logs and the release executable fingerprint.

Full-corpus old/shadow/new/original-kill-switch checks pass for all four units:
**4,867 shadow comparisons, zero mismatches**, across 16 unit/mode checks.
The retained eight native ARM32 recordings each match two fresh probe runs;
the native CPU/exclusive-tag probe also passes. Generated shadows are reused.

[Validation](validation.json) audits **67 retained artifact hashes**, including
all **seven corpora**, generated bindings, mapping tables, oracle pyd and prior
implementations outside the three intentionally edited files. All **39 original
source/test fingerprints** match the clean pinned Triton checkout at
`0ff0315021c416995e169334b25eb84f818caaeb`. The baseline and pre-change snapshots
also verify that value methods/characterization logic are unchanged after
formatting, and CPU changes only add the metadata trait implementation. Cargo.lock
adds one local package and four local dependency links, with no registry changes.
No original source, recording, known difference or float tolerance changed.

## Repeat checks

From the Ferriton root, using the patched sibling rust-anything executable for
the existing native C++ size sources:

```powershell
python rust/value-integration/verify.py --run-gates --run-workspace --run-shadows
cargo run -p ferriton-aarch64-core --example shared_metadata --release --locked
```

Run `verify.py` without flags to audit saved results and current sources and
dependencies. It writes only this checkpoint's reports, preserving earlier
checkpoint reports. It does not replace recordings. [PORT_MAP.md](../PORT_MAP.md)
was regenerated; map --check finds no changed upstream adapters. The seven thin
adapters do not represent the entire C++ execution dependency closure.

## Next boundary and limits

Next is a bounded concrete CPU facade/typed decoder integration using these
shared values. Preserve CPU-specific write rejection, backing-storage aliases,
callback counts, memory validation/wrapping and ARM32 Thumb/IT state. Metadata
IDs alone do not replace concrete register handles or Context callbacks.
Characterize the facade's operations before adopting it in the graph core.

AST-bearing MemoryAccess, instruction effects/expression references, shared
mutable graphs, callback reentry, engines and ARM execution remain open in
[the approved plan](../semantics-plan.md). Solver/LLVM choices remain separate.
Validation covers the current Windows host and finite corpora. Capstone remains
Rust 5.0.6 versus oracle 5.0.7; other release targets require validation.
