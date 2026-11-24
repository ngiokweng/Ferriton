# ADR-083 preservation audit

The user approved ADR-082's concrete Context/scoped mode-controls unit.
Claim `codex-callback-mode-2026-11-24` captures the pre-implementation dirty
workspace in [baseline.json](baseline.json), before bridge/record/production
edits. All 4,933 previously existing files are byte-accounted for.

4,927 files remain unchanged in place. Six approved files have exact archived
before-images: Cargo.toml, Cargo.lock, arm-context-core/src/lib.rs, MAP.md,
HANDOFF.md and DECISIONS.md. The full production/configuration change is
recorded in [implementation.patch](implementation.patch). The core patch
adds only owning clear_modes and scoped set_mode/clear_modes; no preexisting
method body or production dependency manifest changes.

Cargo.toml adds only `rust/callback-mode-unit`. Removing that member recovers
the previous parsed manifest. Cargo.lock adds only the local verification
package; removing it recovers every prior dependency entry and lock metadata.
The locked offline production dependency tree contains no PyO3, oracle or
verification package. Python stdlib JSON is used only by the verification
adapter, through its existing generated PyO3 dependency.

The original adapter copy changes only its observer DLL path. The initial
2,783-case recording, recorded-from source pin, original generated manifest,
bindings, loader, build script and reference are sealed by
[recording.json](recording.json). Adding `size_sources` to the new manifest
names the existing adapter and native observer for the source-aware size
check; removing just that field recovers the recorded manifest. Generated
bindings and frozen cases are not edited.

The 2,572-input native plan, complete observations, model, observer, fixtures,
research and validation receipts remain unchanged. Twelve additional JSON
cases are recorded separately; they do not replace or widen prior expected
results. No known-difference file, source activation or float tolerance is
introduced. Each extra case has a native baseline and ten deterministic
comparisons before direct native/Rust replay.

All 39 source-lock entries, 51 researched native sources and the pinned
checkout at `0ff0315021c416995e169334b25eb84f818caaeb` are verified. Native
Triton, Capstone, observer DLLs and the retained source-aware gate executable
retain their identities. The native observer and Rust snapshot queries drop
temporary registry copies before controls/callbacks, preserving the measured
ownership boundary. Selected seed/counter evidence does not establish full
weak-lifetime or application equivalence.

The new verifier imports/rebinds historical retained replay/map mechanics
only in memory, with this checkpoint's output root and preservation callback.
No historical verifier or report is edited or resealed. The new
[validation receipt](validation.json) seals current sources, tests,
documentation, behavior/gate/shadow results, benchmark and measured map.
Fresh retained replay covers all 43 older adapters and 69,562 cases. The map
contains 44 adapters and 72,345 recorded cases, with unchanged source pins.

All work remains at this completed implementation checkpoint. No subsequent
unit or original-source binding activation is included.
