# Instruction-expression implementation preservation audit

The user explicitly approved the concrete ADR-060 register/volatile creation
plan. Claim `codex-instruction-expression-2026-11-23` implements that one unit
under ADR-061. [Checkpoint](../instruction-expression-unit/CHECKPOINT.md) |
[Validation](../instruction-expression-unit/validation.json).

The [baseline](baseline.json) records 2,441 preexisting files. Verification
preserves 2,433 files byte for byte and checks exact before-images for eight
approved paths: Cargo.toml, Cargo.lock, the two production sources, MAP,
HANDOFF, DECISIONS and GLOSSARY. This includes existing dirty ADR-055/057/059
work and all ADR-060 planning evidence. The
[implementation patch](implementation.patch) compares production against these
before-images, preserving the earlier dirty changes. The manifest adds only
this bridge workspace member; Cargo.lock adds only its package entry. Every
existing dependency entry and all production dependency manifests are unchanged.

The [recording receipt](recording.json) pins 1,221 native cases captured before
production edits, including all 1,010 frozen inputs, plus generated bindings,
the wrapper, recording fingerprint and reference facade. The
[original manifest](recorded-manifest.json) is archived; its sole later addition
is `size_sources`, listing the facade and two frozen native fixture sources.
Verification checks that the facade differs from the combined candidate only
in its planning path. Both observers, models, inputs and expected outputs stay
byte-matched. The first diff matched 1,213 cases; the remaining eight exposed
the C++ fixture's `\u000a` spelling versus serde's `\n`. A verification-only
JSON formatter now retains native control-character spelling. Production graph
printer output and recorded expectations were not modified.

Production reuses the existing registry, graph, CPU metadata, expression
handles, instruction effects and callback dispatcher. The static insertion
reader closure permits parent-read reentry without a registry borrow. Raw
physical synchronization avoids the ordinary setter's owner concretization.
Brief fallible instruction borrows permit nested creation and inspection.
No production crate, dependency, alternate evaluator/registry or unsafe code
was added. Serde and PyO3 dependencies belong only to this verification bridge.

The native reference remains commit
`0ff0315021c416995e169334b25eb84f818caaeb` under
`rust/oracle-native/triton-pinned`. Verification checks all 39 source-lock
entries, additional covered native sources, Triton/Capstone binary hashes,
both frozen observers and source fingerprints, and isolated Python 3.14.6.
The newer sibling Triton remains untouched. Retained replay rebinds obsolete
binary assertions only in process-local adapter copies after source/runtime
verification; it keeps source checks and all expected behavior.

The scoped rust-anything 3.3.0 executable is the existing audited
[ADR-055 tool build](../context-lea-integration/tool.json). Each verification
process verifies its patch, source and executable fingerprints. It accounts
for fingerprinted native `size_sources` and permits an in-memory relocated
reference root. All checks and the 3x-plus-50 size limit stay active. The new
gate counts 881 Rust lines against 373 facade/native lines (2.4x); its generic
report labels the combined reference as Python. Gate's crate-local lockfile
warning is covered by the actual root lockfile and locked offline workspace
checks. Structured fixture errors are returned observations; independent
models and typed tests check their partial state, beyond the generic gate's
exception check.

Historical gates run in isolated workspace copies. Original manifests,
recordings, generated wrappers and reports stay unchanged. Mirrors preserve
historical CRLF for ARM32, symbolic-engine-copy and symbolic-memory-area, and
LF for other references. [Relocation receipts](manifest-relocations.json),
[retained gates](gates.json), [the new gate](gate.json) and the
[measured map](PORT_MAP.md) describe this checkpoint. Generated bindings and
shadow modules remain tool-owned; source activation is outside this checkpoint.

Builds precede loading Windows DLLs. Native/Rust replay, gates and benchmark
run in separate processes. Benchmarking runs after build and replay processes
exit. Logs, compiled libraries and relocation workspaces are ignored. The
final validation records preservation, source/test/document fingerprints,
native repetition, independent invariants, exact printers, four shadow modes,
retained replay, gates, workspace checks and a bridge-inclusive fixture
benchmark. Adapter coverage does not establish complete Triton API or ARM
instruction execution coverage.

All 1,221 new recorded cases match exactly, including all 1,010 frozen inputs.
Both unchanged observers reproduce 784 scenarios ten times each. Independent
models check 23,653 invariant assertions over 8,274 semantic observation rows
per pass; 6,018 three-printer rows retain exact native output. Each of four
shadow modes matches all 1,221 calls with zero mismatches. The new and all 32
retained gates pass 12/12. All 40,479 retained cases freshly match native code
and rebuilt Rust. The measured map contains 33 adapters and 41,700 exact cases.
Workspace formatting, locked offline all-target check, Clippy with warnings
denied, 635 tests, debug modules and release compilation pass.

The bridge-inclusive fixture benchmark is 139.22 us native versus 16.96 us Rust, 8.21x.
It measures serialized characterization calls, including transport and printing;
it does not measure ARM instruction execution or general application speed.
Tool verdict: Ship it: every function is faster in Rust, call included.

