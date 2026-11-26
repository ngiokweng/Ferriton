# ARM architecture inspection and patch preparation

Complete under ADR-133; implemented by `codex-architecture-info-2026-11-26` under ADR-133 and ADR-112.
One capability includes runtime architecture metadata, register/parent inventory,
ID and value classification, parent resolution, raw NOP creation, owner/scoped
entry points and executable consumers on AArch64, ARM and Thumb.

Acceptance: select the architecture at runtime; discover its general-register
width, endian and canonical parent registers; initialize an input register with
37; prepare its NOP at address 0x1000 and execute it; preserve input and advance
PC by the native instruction width. Repeat after architecture and Thumb changes.
Queries must not run concrete callbacks or alter CPU, modes or engine state.

Characterize invalid/unconfigured/foreign register IDs, flags versus ordinary
registers, register-value parent metadata, all native register IDs, inventory
membership, raw instruction defaults, direct architecture switches and callbacks
that inspect the owner and execute prepared NOPs.
Sort unordered native inventory observations by ID; native pointer-set iteration
order is outside the existing compatibility boundary, not silently reproduced.
Return owned Rust metadata to avoid exposing native CPU pointer lifetimes.

Impact: Context's metadata facade and required scoped entry, existing CPU metadata
and NOP processing. Focus on public metadata/patch tests and exact native diff
during development. At integration run CPU/value/Context/callback/NOP/simplifier
gates, every retained native/Rust corpus, all shadow modes, workspace fmt/check/
Clippy/tests/debug/release, measured map, dependency audit and bridge benchmark.
Bind receipts to final sources, recordings and DLLs. Preserve prior evidence.
Solver/LLVM inclusion, DOT equivalence, other targets and arbitrary native aliases
retain their separate decisions.

Replacing an architecture from a callback suspended inside that CPU can destroy
the native read's receiver. It is outside this capability's existing lifecycle
boundary; the finite corpus does not claim equivalence for that native crash.
