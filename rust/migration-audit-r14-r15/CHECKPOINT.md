# R14–R15 build, delivery and contract acceptance

The user authorized the remaining audit work on 2026-11-28. This milestone
continues the completed R01–R13 ARM Rust SDK; it preserves earlier exact
recordings and receipts. See the [plan](../migration-audit-r14-r15-plan.md),
[reviewed contracts](contracts.md) and [platform contract](platform/README.md).

R14 provides Windows/Linux/macOS SDK CI at Rust 1.97 and stable, plus the Linux
native backend matrix. LLVM retains the Windows C API library and discovers
version-matched Unix shared library names through llvm-config. The isolated
installation consumer now actually runs all three optional backends. Default
verification uses online Cargo resolution; offline use is explicit, and new
receipts no longer overwrite historical SDK acceptance.

R15 maintains the original header/caller-test denominator, capability contracts,
Rust source/declaration candidates, exclusions and audit item status. Its
validator rejects source drift, missing evidence and stale current ledger
blockers. These are inventory counts, not proof of all original APIs or inputs.

The [joint verifier](verify.py) requires current-source workspace quality/build
checks, eight forwarded backend configurations, unchanged LLVM exact replay and
gate, executable LLVM build-script branch tests, isolated SDK runtime acceptance,
reviewed contracts and preserved historical JSON/JSONL evidence plus Cargo.lock.
Its current results are recorded in [validation.json](validation.json).

The local milestone passes workspace fmt/check/Clippy, **1,448 tests**, Debug
and Release, **eight backend configurations** and **16 public Solver tests**.
The unchanged LLVM corpus matches **1,481/1,481**; the reviewed gate passes
**14/14**, retaining its strict 13/14 result and the native error-path proof.
Build-script dispatch/error tests pass **12/12**, and the contract validator
passes five regression tests. Both default and all-backend SDK installations
verify 471 inventoried files from the same rebuilt 472-file archive and execute
outside the checkout; all-backend mode actually runs Z3, Bitwuzla and LLVM.
**4,914** historical JSON/JSONL evidence files and Cargo.lock remain unchanged.
The local claim is closed; actual additional-host acceptance remains pending.

The installed rust-anything 5.0.1 strict gate cannot recognize the LLVM Python
observer's caught exceptions returned as JSON. Its complete
[strict receipt](llvm/gate-strict.json) is retained. As in the preceding Solver
milestone, the reviewed gate changes only that accounting result after native
execution traces reach both explicit raise sites with unchanged recorded inputs
and exact recorded outputs. [The trace proof](llvm/caught-errors.json),
[reviewed gate](llvm/gate.json) and [exact replay](llvm/diff.json) remain separate.
This does not introduce a case waiver or claim a native LLVM corpus rerun.

Linux/macOS execution remains pending: this host has no installed Linux WSL
distribution, Docker host or macOS runner. Configured CI and simulated target-OS
build-script branches do not establish real Unix compiler/linker/loader results.
The complete historical native corpora and the R12 timing suite are carried
forward as historical evidence, not represented as rerun in this delivery wave.
Original Python/C++ replacement APIs, x86/RISC-V and registry publication remain
outside the selected Rust SDK scope.

Reproduce the complete configured Windows milestone:

```powershell
. .\rust\migration-audit-r11-r13\environment\dev-env.ps1 -Llvm
python rust/migration-audit-r14-r15/verify.py --run --offline --native-root ../Triton
```

Join existing receipts and reject stale inputs without repeating Cargo builds:

```text
python rust/migration-audit-r14-r15/verify.py --native-root ../Triton
```

For portable production-only checks on a new host, run
`python rust/migration-audit-r14-r15/platform/check.py`; configure native SDKs
and add `--matrix` for all backend combinations. Its output lives under
`target/platform`, independent of the Windows milestone receipts.

The `apply-experience` index was checked read-only from the configured library.
It contained Android/reverse-engineering entries, with no matching Rust SDK or
cross-platform delivery experience; no sample-specific method was imported.
