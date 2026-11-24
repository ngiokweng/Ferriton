# Operand AST implementation preservation audit

The user explicitly approved implementation of the concrete ADR-056 unit
with “開始實作此單元”. Claim `codex-operand-ast-2026-11-23` implements it
under ADR-057. [Implementation](../operand-ast-unit/CHECKPOINT.md) |
[Validation](../operand-ast-unit/validation.json).

The [baseline](baseline.json) contains 2,209 preexisting files. Verification
preserves 2,201 files byte for byte and checks exact before-images of eight
approved paths: the workspace manifests, two production sources, MAP,
HANDOFF, DECISIONS and GLOSSARY. It includes the preexisting dirty ADR-055
work and every frozen ADR-056 artifact. The [implementation patch](implementation.patch)
compares production changes to this boundary instead of to Git HEAD.

The [recording receipt](recording.json) pins all 4,917 cases recorded before
production edits, the source adapter, recording fingerprint and generated
wrappers. [recorded-manifest.json](recorded-manifest.json) retains the
original generated manifest. Its only current configuration addition is
`size_sources`, naming the Python transport and both native `.cpp` fixture
sources for meaningful size accounting. No expected result is replaced.
The original and supplemental observer libraries retain their frozen hashes.

The oracle remains Triton commit `0ff0315021c416995e169334b25eb84f818caaeb`
in `rust/oracle-native/triton-pinned`, with Capstone 5.0.7 and isolated
Python 3.14.6. Verification checks all 39 source-lock entries, additional
native source hashes, the rebuilt Triton DLL and both observer DLLs. The
newer sibling Triton remains untouched. Historical replay code rebinds only
obsolete binary pins in process-local copies, after those source and
runtime checks. Original source assertions and expected outputs stay active.

The scoped rust-anything 3.3.0 tool is reused from the audited
[ADR-055 build](../context-lea-integration/tool.json), with its source patch,
patched source hashes and executable fingerprint checked on each run. Its
patch counts configured native sources and supports an in-memory root
override for relocated historical references. All checks and the original
3x-plus-50 size bound remain enabled. The new unit's gate counts 600 Rust
code lines against 336 original transport/native code lines (1.8x).
The workspace lockfile additionally receives locked offline verification.

Historical gates run in isolated workspace copies so their manifests,
wrappers, recordings and old reports remain unchanged. Reference mirrors
preserve the recorded CRLF convention for ARM32, symbolic-engine-copy and
symbolic-memory-area, and LF for the other adapters.
[manifest-relocations.json](manifest-relocations.json) records those copies;
[gate reports](gates.json) and [the measured adapter map](PORT_MAP.md) record
their results. The new unit's gate is [here](gate.json). Generated binding
and shadow modules remain tool-owned; no original adapter is activated.

The full verifier runs compilation before retained DLL loading and runs
benchmarking after build/replay processes exit. Detailed logs, compiled
libraries and relocation workspaces are ignored. Final evidence retains
the production/test hashes and links native repetition, model checks,
four shadow modes, retained replay, gates, workspace checks and benchmark.
