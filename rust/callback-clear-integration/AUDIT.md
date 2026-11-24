# ADR-089 preservation audit

[Validation receipt](validation.json) |
[Implementation patch](implementation.patch) |
[Recorded artifact pins](recording.json) |
[Generated artifact pins](generated.json) |
[Initial file boundary](baseline.json).

The initial dirty workspace contained 5,487 relevant existing files.
`verify.py::preserve` hashes 5,481 of them in place and checks the exact
before-images of these six approved files under `before/`:

| File | Approved change |
| --- | --- |
| Cargo.toml | Add only callback-clear verification workspace member |
| Cargo.lock | Add only ferriton-callback-clear; retain every prior package entry |
| rust/arm-context-core/src/lib.rs | Add scoped clear delegate and owning/scoped documentation |
| rust/MAP.md | Record ADR-089 status, evidence and continuation boundary |
| rust/HANDOFF.md | Point to this checkpoint and reproduction instructions |
| rust/DECISIONS.md | Append ADR-089; preserve all previous decisions |

The production patch adds ten lines: owning documentation and the scoped
delegate/documentation. The existing loops, Rc cursor helper, storage,
suppression and engine algorithms remain byte-identical. No production
manifest or existing dependency entry changes. The normal dependency tree
for ferriton-arm-context-core remains free of PyO3 and oracle dependencies.

The approved ADR-088 plan, native/model observations, input corpus, verifier
and source inventory remain frozen. Native DLLs are loaded from that planning
checkpoint. The new reference differs from its approved adapter only in its
observer DLL path. Before the production change, rust-anything recorded
3,500 cases including all 3,289 frozen inputs. Their exact bytes and original
manifest are pinned in recording.json/recorded-manifest.json. The only
post-record manifest addition is the two source-aware size inputs. Generated
bindings, loader, build script, README, ignore file and shadow are byte-pinned.

All 39 source-lock entries, 52 researched native sources, pinned checkout,
observer/triton/capstone DLLs and retained source-aware gate executable are
checked. Native replays preserve every original source check; historical
binary pin rebindings occur only in memory, as the retained verifier records.
No historical verifier, recording source pin, report or baseline is resealed.

Native idle-clear replay and the nine direct Rust-only active-clear tests
retain distinct proof domains. No native active-clear witness, tolerance
change, known-difference waiver or source activation is introduced.
