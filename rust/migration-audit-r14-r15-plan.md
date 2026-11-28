# Migration audit R14–R15 integration plan

The user authorized continuation of the remaining items in `MIGRATION_AUDIT.md`
on 2026-11-28. R01–R13 already have module milestones; preserve their original
recordings, strict failures, accepted differences, test floors and receipts.
This wave continues delivery and acceptance for the existing ARM Rust SDK.
It does not add architectures, original-language bindings or registry publication.

| Module | Work and acceptance |
| --- | --- |
| R14: platform delivery | Remove Windows-only LLVM linkage assumptions; prepare Windows/Linux/macOS CI at the declared minimum Rust version and stable; provide native backend setup and linked runtime tests. Rebuild and install the SDK outside the checkout. Distinguish locally executed checks from CI jobs awaiting their first run. |
| R15: contracts and acceptance | Maintain one source-header/capability inventory with explicit Rust entry points, evidence and exclusions. Inventory production public declarations without treating declaration counts as semantic equivalence. Correct stale current ledger entries and supply one source-bound verification entry point. |

Implementation proceeds as complete modules, with focused checks during editing
and a single current-source integration milestone. The local milestone runs
workspace fmt/check/Clippy/tests/Debug/Release, all eight configured backend
combinations, public Solver consumers, the affected LLVM adapter gate and exact
recorded replay, isolated SDK installation with actual backend execution,
contract validation and historical-evidence preservation.

The available machine is Windows x64 MSVC. It has no Linux WSL distribution,
Docker host or macOS host. Adding a CI matrix is verifiable here; passing its
Linux/macOS jobs is an external execution result and remains pending until
those runners actually execute. No workflow dispatch, commit, push, package
publication or remote release is required for the local milestone.

Historical performance remains the R12 measurement on its recorded artifacts;
this build/delivery wave makes no new speed claim. Existing ownership,
allocation-order, arbitrary-object and finite-ISA boundaries remain explicit.
The existing reviewed treatment of caught Python observer errors applies to
the LLVM gate: preserve the strict false-negative receipt, trace every explicit
raise with unchanged native inputs/results, and leave all other checks intact.

Local integration is complete. See [checkpoint](migration-audit-r14-r15/CHECKPOINT.md)
and [acceptance](migration-audit-r14-r15/validation.json). R14's actual Linux/macOS
execution and clean Windows/macOS optional-native deployment remain pending;
R15's maintained contract and unified local acceptance are delivered.
