# Migration audit R11–R13

Authorized 2026-11-28. Claim: `codex-migration-audit-r11-r13-2026-11-28`.
Follow the complete-module rules in `RULES.md`; preserve historical recordings
and existing native behavioral contracts. The new computer's Triton checkout is
`D:\Github\Triton`; discover tools and rebuild references rather than rewriting
historical absolute paths or pretending previous-machine receipts were rerun.

R11 executes all 79 image symbols through real native/Rust ARM consumers,
including the required caller state for internal, allocator and syscall helpers.
Keep catalog/image equality separate from execution evidence; report native
unsupported forms and mismatches explicitly and fix defined compatibility gaps.

R12 measures the complete historical slow workloads on this machine using
explicit build profiles, repeated samples and exact replay. Remove measured
avoidable costs without changing behavior. Preserve slow results and separate
bridge measurements from typed consumers; user acceptance of residual slowdowns
cannot be inferred from authorization to optimize.

R13 follows the user's explicit selection of a Rust package, excluding a new
Python object API or C++ ABI project. Add a unified `ferriton` crate preserving
core type identity, version local dependencies, and make patched Capstone resolve
from external consumers. Export a source SDK containing all 13 cores, physically
materialized shared source, required assets/licenses and source hashes. Validate
the extracted archive with an independent consumer outside the checkout, without
Python/Triton or consumer-side patches. crates.io publication is not requested.

Integration requires focused native/Rust replay, relevant gates/bench/shadow,
workspace formatting/check/Clippy/tests/build, SDK checksum and isolated-install
validation, plus an honest current-host backend matrix. Do not represent missing
SDKs or current-native MOV disagreements as passing tests. R14/R15 remain outside
this wave apart from build setup and documentation required by R11–R13.
