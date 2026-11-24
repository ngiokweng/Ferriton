# Instruction-read implementation preservation audit

The user explicitly authorized Rust implementation and gate verification of
the concrete ADR-058 plan. Claim `codex-instruction-read-2026-11-23` implements
that one unit under ADR-059. [Checkpoint](../instruction-read-unit/CHECKPOINT.md) |
[Validation](../instruction-read-unit/validation.json).

The [baseline](baseline.json) contains 2,322 preexisting files. Verification
preserves 2,314 files byte for byte and checks exact before-images of eight
approved paths: Cargo.toml, Cargo.lock, the two production sources, MAP,
HANDOFF, DECISIONS and GLOSSARY. This boundary includes the preexisting dirty
ADR-055/057 changes, every old recording and generated wrapper, and all
ADR-058 planning artifacts. The [implementation patch](implementation.patch)
compares the production delta to that boundary instead of to Git HEAD.
The workspace lockfile adds only the new characterization bridge; existing
package entries and production dependencies remain unchanged.

The [recording receipt](recording.json) pins 1,514 native cases captured
before production changes, including all 1,303 frozen planned inputs.
Every frozen output matched byte for byte before the recording was sealed.
The receipt also pins the reference adapter, recording fingerprint and
generated bindings. [The recorded manifest](recorded-manifest.json) retains
the generated configuration. The only later manifest addition is
`size_sources`, listing the reference facade and two native fixture sources.
The reference facade differs from the combined candidate only in its
relative native-build location. Neither native observer is rebuilt or edited.

The existing registry owns all graph and effect behavior. Its already-read
memory projection keeps old address/size, current memory/LEA and concrete
value separate. Context performs the callback-enabled physical read before
borrowing that registry. Instruction helpers reuse the existing decorated
builders and effect sets. Thin Context forwarding methods expose existing
registry snapshots, callback-free seed-expression construction and physical
memory-variable synchronization for preservation observations. Expression
pointer comparison observes shared ownership directly. No alternate registry,
graph evaluator, production crate, dependency or unsafe code is introduced.

The reference remains Triton commit `0ff0315021c416995e169334b25eb84f818caaeb`
under `rust/oracle-native/triton-pinned`. Verification checks all 39 source-lock
entries, the additional covered native sources, the rebuilt Triton and Capstone
binaries, both frozen observers and their source fingerprints. The newer
sibling Triton remains untouched. Native replay rebinds historical binary pins
only in process-local adapter copies after verifying source and runtime hashes;
it retains all source assertions and expected outputs.

The scoped rust-anything 3.3.0 executable comes from the audited
[ADR-055 build](../context-lea-integration/tool.json). Every verification
process checks its patch, patched source hashes and executable fingerprint.
That patch counts fingerprinted native `size_sources` and permits a relocated
source root in memory. All gate checks and the 3x-plus-50 size limit remain
active. The new gate counts 914 Rust code lines against 433 facade/native
code lines (2.1x); its generic report labels the combined reference as Python.
The crate-local lockfile warning is covered by the real workspace Cargo.lock
and the additional locked offline workspace checks.

Historical gates run in isolated workspace copies. Their original manifests,
wrappers, recordings and reports remain unchanged. Mirrors preserve historical
CRLF for ARM32, symbolic-engine-copy and symbolic-memory-area, and LF for the
other references. [Relocation receipts](manifest-relocations.json),
[retained gate reports](gates.json), [the new gate](gate.json) and
[the measured adapter map](PORT_MAP.md) describe the current run.
Generated binding and shadow modules remain tool-owned. Source activation
is outside this checkpoint.

The verifier compiles before loading retained Windows DLLs and uses separate
processes for subsequent phases. Benchmarking runs after build/replay/gate
processes exit. Logs, compiled libraries and relocation workspaces are ignored.
The final validation records source/test/document hashes, native repetition,
independent semantic checks, exact printers, shadows, retained replays, gates,
workspace results and the bridge-inclusive fixture benchmark. The measured
map describes adapter coverage, not complete Triton API or ARM execution.
