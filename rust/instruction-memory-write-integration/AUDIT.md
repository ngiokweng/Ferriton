# Memory-creation implementation preservation audit

The user approved the concrete ADR-062 plan. Claim
`codex-instruction-memory-write-2026-11-23` implements that one unit.
[Checkpoint](../instruction-memory-write-unit/CHECKPOINT.md) |
[Validation](../instruction-memory-write-unit/validation.json).

The [baseline](baseline.json) inventories 2,587 preexisting files. It preserves
2,575 files byte for byte and exact before-images for twelve approved paths:
the root Cargo manifest/lockfile, MAP/HANDOFF/DECISIONS/GLOSSARY, the shared AST
implementation, Context's two sources, the architecture-values trait and both
real ARM CPU implementations. This includes all earlier dirty work and frozen
ADR-062 planning artifacts. Four scalar-boundary files were added to the
approved-path list only after matching their initial inventory hashes and
archiving their unchanged bytes before editing; no inventory hash was refreshed.
The [production patch](implementation.patch) compares these before-images to
the final implementation. Existing dependency entries and production manifests
are unchanged; the root workspace/lockfile add only this verification package.

The [recording receipt](recording.json) pins 1,641 native cases, including all
1,430 frozen inputs, captured before production edits. It also pins the generated
bindings, wrapper, fingerprint and native facade. The
[recorded manifest](recorded-manifest.json) differs from the final manifest only
by `size_sources`, identifying the facade and frozen native C++ observer. The
reference facade differs from the frozen candidate only in its native-build
path. Existing observers, models, expectations, recordings and verification
scripts remain byte-matched. The initial Rust fixture incorrectly dropped its
variable node before reusing it; retaining the node corrected that fixture
lifetime without changing production variable semantics or recorded outputs.

Production shares existing graph, weak registry, byte owners, cache, array
history, instruction effect and callback infrastructure. No borrow crosses a
callback. Raw writes avoid concretizing newly installed owners; explicit
callback concretization uses the existing synchronization path. Operand-aware
CPU writes preserve independent public bit metadata and native late error
precedence. Both CPUs have typed tests for direct creation and Context reentry.
No production dependency, second evaluator, unsafe implementation or source
activation was introduced.

Verification checks the pinned native commit, all 39 source-lock entries,
additional native sources, frozen fixture source and binary hashes, isolated
Python 3.14.6, and unchanged sibling Triton checkout. The audited gate executable
and source patch are reused from `context-lea-integration`; fingerprints are
included in the validation report. Historical references and receipts are not
rewritten to accommodate this checkpoint.

Retained gates run against isolated workspace copies with current production
sources, byte-matched references and explicit path relocations. Arm32,
symbolic-engine-copy and symbolic-memory-area retain their recorded CRLF;
other references retain LF. The new gate runs in the real workspace. The
measured map uses fresh gate/diff receipts; native and rebuilt Rust replay are
also fresh. [Relocations](manifest-relocations.json) |
[Retained gates](gates.json) | [New gate](gate.json) | [Map](PORT_MAP.md).

Native pointer ties use the already frozen ADR-029 observation rule: preserve
MemoryAccess comparator order and order equivalent-key old/current members by
input identity, checking both values. Production effect ordering is unchanged.
The verifier repeats the frozen native/model corpus independently of Rust;
printer strings and unchecked fields are regression evidence.

Logs, compiled binaries and relocated workspaces are ignored. Final source,
test, documentation and evidence fingerprints are recorded in validation.json.

All 1,641 new cases match exactly, including all 1,430 frozen inputs.
Four shadow modes each match 1,641 calls with zero mismatches; the new and
all 33 retained gates pass 12/12. All 41,700 retained cases freshly match
native code and rebuilt Rust. The measured map contains 34 adapters and
43,341 exact cases. Workspace formatting, locked offline all-target check,
Clippy with warnings denied, 647 tests, debug modules and release build pass.

The bridge-inclusive fixture benchmark is 456.11 us native versus 200.85 us Rust, 2.27x.
It measures serialized characterization calls, transport and printing; it
does not measure ARM instruction execution or whole-application speed.
Tool verdict: Ship it: every function is faster in Rust, call included.
