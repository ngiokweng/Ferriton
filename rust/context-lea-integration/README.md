# Context LEA implementation audit

The user approved the ADR-054 single-unit plan with "是". ADR-055 implements
that unit under claim `codex-context-lea-2026-11-23`.

The [implementation baseline](baseline.json) contains 2,103 preexisting
files. The verifier preserves 2,095 files byte for byte and checks exact
before-images of the eight approved paths in `before/`: workspace manifests,
the two production sources and four migration documents. The frozen
ADR-054 planner, native observer, inputs, expectations, research and old
validation are included in that immutable baseline. Its production-preservation
check intentionally describes the earlier checkpoint; use the new
[implementation verifier](../context-lea-unit/verify.py) for the authorized
production changes.

[recording.json](recording.json) fingerprints the 471-case recording made
before production changes. All 260 frozen observations are present.
`recorded-manifest.json` preserves the generated manifest's original bytes.
The current manifest adds only `size_sources`, naming the Python transport
and its native observer for meaningful source-size accounting. The verifier
checks that exact configuration difference and the original recording hash.
No case or expected output is replaced.

The native oracle uses a detached worktree at
`0ff0315021c416995e169334b25eb84f818caaeb`, Capstone 5.0.7 and isolated
Python 3.14.6. The verifier checks all 39 source-lock entries, additional
native source fingerprints and the rebuilt DLL hash. Historical adapters'
obsolete DLL-only pins are rebound in process-local module copies after
those checks. Source assertions and exact expected results remain active.
The sibling Triton at `3f8f04dc` remains untouched.

Historical manifests refer to the prior Windows account. Gate verification
copies the workspace into ignored `relocated-crates/`, keeping the same
dependency topology and source bytes. Native `size_sources` paths in those
copies point to the original verified sources. A separate reference mirror
reproduces the recorded line endings: ARM32, symbolic-engine-copy and
symbolic-memory-area use CRLF; the others use LF. No historical manifest,
wrapper, source, case or difference report is edited.

The gate tool is built from the cached published rust-anything 3.3.0 source.
[tool.patch](tool.patch) adds configured native size-source accounting and
an in-memory `RUST_ANYTHING_SOURCE_ROOT` override for verified relocation
copies. It preserves every check and the original 3x-plus-50 size limit.
The Windows debug executable uses a 16 MiB linker stack because its original
stack overflowed during gate analysis. [prepare_tool.py](prepare_tool.py)
checks upstream source hashes, reapplies the patch and builds offline.
[tool.json](tool.json) pins the source patch; [tool-build.json](tool-build.json)
records the compiler and actual executable fingerprint for the current build.
Windows PE rebuilds can change binary bytes, so each build gets its own receipt.

Each of the thirty units runs all twelve gate checks. The 29 retained reports
are in `gates/`, and the new unit's result is [gate.json](gate.json). The
workspace additionally runs formatting, check, Clippy with warnings denied,
tests and release compilation with locked offline dependencies. A dependency
tree check confirms the typed Context core has no PyO3 or oracle dependency.

[port-map.json](port-map.json) and [PORT_MAP.md](PORT_MAP.md) come from
`rust-anything map --check` and `map --write` over those isolated copies.
The historical root `rust/PORT_MAP.md` stays intact. Detailed temporary logs
and rebuilt binaries are ignored. The final [validation](../context-lea-unit/validation.json)
links the measured results and fingerprints the production sources and tests.
