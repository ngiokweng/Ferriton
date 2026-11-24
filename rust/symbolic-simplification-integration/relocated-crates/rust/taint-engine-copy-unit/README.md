# ARM TaintEngine copy and assignment

ADR-051 implements the single ARM32/AArch64 unit approved by the user's
"是" after [ADR-050's native plan](../taint-engine-copy-plan.md).
The existing binding-free `TaintEngine` now implements `Clone` and
`assign_from(&mut self, source: &Self)`. Both copy the parent-register and
wrapped byte-address sets independently and share the source modes.
Assignment replaces the destination's previous membership and mode handle.

The core deliberately stores neither a CPU borrow nor a symbolic-registry
borrow. Its caller preserves the native dependency policy:

| Operation | Registry for later propagation | CPU for register enumeration |
| --- | --- | --- |
| Copy construction with `clone` | Source registry | Source CPU |
| Assignment with `assign_from` | Source registry | Receiving engine's original CPU |

Native assignment cannot rebind its C++ CPU reference. Cross-architecture
assignment therefore retains foreign register IDs and reports the receiving
CPU's exact invalid-register error during enumeration. Both physical CPU
states stay unchanged. The verification adapter owns both real CPU cores
and passes the selected owner explicitly; it does not manufacture register
metadata or add an owning Context.

Memory propagation continues to use current source-registry byte owners,
including replacements made after copying. Retained old expressions and
the destination registry stay distinct, even when numeric expression IDs
collide. The existing immediate-union return/flag behavior is preserved.
Dropping the source taint object is supported while the separately borrowed
CPU and symbolic registry remain alive. Safe snapshot assignment covers
self-assignment without raw pointers or `unsafe`.

The observer recorded 416 cases before production changes, including all
205 frozen native inputs. The recordings and generated wrappers remain
byte-identical. All 416 cases match exactly, and the new unit passes all
twelve checks with the repository's pinned source-built rust-anything 2.1.0.
Its `size_sources` check includes the native observer and Python entry point.
The root workspace `Cargo.lock` is retained; gate's per-unit lockfile notice
does not indicate an unlocked workspace build.

All 27 retained adapters freshly replay 32,708/32,708 cases against both
the native implementations and rebuilt Rust modules. Together with this
unit, the map contains 28 adapters and 33,124 cases. All 21 affected gates
pass twelve checks; the other seven adapters also rebuild and diff exactly.
Old, shadow, new and original-override modes each match 416/416 calls with
zero mismatches.

Locked offline workspace formatting, check, Clippy with warnings denied,
all 597 tests and the release build pass. The scenario benchmark measures
268.81 us native versus 68.45 us Rust, a 3.93x speedup including Python calls,
JSON parsing/serialization and graph-fixture construction. This is a
measurement of the characterization adapter, not typed-core copying or
ARM instruction execution performance.

Reproduce the implementation checkpoint from the repository root:

```powershell
python rust/taint-engine-copy-unit/verify.py
```

The verifier repeats the frozen native contract ten times, rebuilds and
replays retained adapters, checks old/shadow/new/original-override modes,
runs the pinned gates and locked offline workspace checks, and captures
the bridge-inclusive benchmark. The six new binding-free tests exercise
both actual CPUs, wrapped bytes, aliases, independent sets, mode ownership,
cross-architecture errors, source destruction and replaced symbolic owners.
Two adapter tests cover JSON integer `-0` and cross-architecture behavior.

[Validation](validation.json) |
[Typed tests](../ast-foundation-core/tests/taint_engine_copy.rs) |
[Preservation audit](../taint-engine-copy-integration/README.md)

ADR-050's plan and planning directory remain frozen historical evidence.
Their verifier checks the preimplementation baseline and rejects the
authorized production delta. Use this unit's verifier for ADR-051.
Context callback reentry/lifecycle, ARM instruction execution, solvers and
LLVM remain separate contracts. Stop after this unit before starting another.
