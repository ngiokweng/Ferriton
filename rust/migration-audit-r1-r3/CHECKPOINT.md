# Migration audit R01–R03 integration

Status: complete. The source-bound [acceptance receipt](validation.json) passes
for the current MOV target and preserved pinned contracts for unaffected inputs.

The user's requested three complete modules are implemented under
[ADR-144](../DECISIONS.md) and the [module plan](../migration-audit-r1-r3-plan.md).
Production remains in the existing binding-free ARM Context, shared AST and
Solver cores. Three PyO3 scenario crates provide independent characterization.

| Module | Delivery | Exact new cases | Gate | Scenario native / Rust | Speedup |
| --- | --- | ---: | ---: | ---: | ---: |
| [R01](../aarch64-mov-lanes-unit/CHECKPOINT.md) | MOV lane insertion, old destination dependencies, taint union and all six callers | 3,375 | 14/14 | 578.606 / 104.605 µs | 5.531x |
| [R02](../dot-unit/CHECKPOINT.md) | Stateful direct and Context DOT exports, slice/legend/metadata and allocation identity | 1,139 | 14/14 | 570.049 / 260.520 µs | 2.188x |
| [R03](../smt-converter-unit/CHECKPOINT.md) | Public forward/reverse Z3 and forward Bitwuzla converters with composable terms and inventories | 958 | 12/12 source-aware | 3,206.052 / 331.378 µs | 9.675x |

All 5,472 new cases match. Each module's four shadow modes have zero mismatches.
These benchmarks include fixture construction, observation, formatting and the
bridge; they establish no application-wide speedup. R03's native private-context
construction and Rust thread-local context reuse also affect the measured work.

The strict R03 gate's 13 successful checks are retained. Its sole size failure
used a Python observer wrapper as the source denominator. The unchanged audited
source-aware runner applies the same size budget to the actual C++ module and
observer, with all its 12 checks passing. Both receipts/tool hashes remain;
there is no budget waiver or expected-output change.

The complete workspace passed fmt, all-target check, warnings-denied Clippy,
1,388 tests and Debug/Release builds at the linked source-bound baseline. A
subsequent DOT-only correction for shared-root metadata has an explicit source
chain: final whole fmt/check/Clippy, Debug/Release builds, 70 AST tests, six
public DOT tests and two DOT transport tests pass. The final eight independent
LLVM/Z3/Bitwuzla feature configurations and seven direct converter consumers
also pass. This distinguishes the baseline full suite from final focused tests.

R01 seals the current sibling Triton's source/runtime and eight unchanged
original regression methods separately from the retained native pin. DOT keeps
its initial 941-case proof and original observer, strengthens multiline block
comparison, and preserves the 1,013-case prefix of the final 1,139 cases.
Shared-root metadata arbitration is supported by 39 compiled MSVC map probes.
R03's initial 958-case recording is unchanged. The retained 9,894 evidence files
and old dependency versions/checksums are checked; the single authorized fixture
builder visibility change retains its exact before-image.

All 380,044 historical inputs still match their original native pin. Rebuilt
Rust matches 379,876 original expectations; the remaining 168 are the authorized
MOV correction, restricted to opcodes `221c184e`, `221c144e` and `223c076e`.
Current native executes those exact inputs twice, matching rebuilt Rust. The
entire 11,491-case SIMD corpus also repeats twice against current native and
matches Rust, with exactly 162 changed results. The other six changed inputs
belong to ARM instruction forms. Their original cases, expectations and false
historical replay receipts remain untouched.

The separate [current-target resolution](runs/58d713f0c156778b/current-target-resolution.json)
therefore validates 379,876 unchanged historical + 168 current-native + 5,472 new
= 385,516 unique inputs across 91 adapters. The re-recorded inputs are not added
to the unique count. Of 11 affected historical gate executions, ten pass
unchanged. The ARM-form gate preserves its six old MOV expectation failures;
all 13 other checks pass, and the six repeated current-native observations
resolve that target change separately. No raw failed gate is relabeled passed.

The integration receipt checks every final source/artifact pin, native seal,
historical preservation boundary and exact resolution input. Reproduce the
recorded source chain from the root:

Seals fingerprint exact checkout bytes. Create a validation checkout with
`git -c core.autocrlf=false clone <repository> <destination>` so the reference
sources keep their recorded bytes; the explicit existing `eol` rules still apply.
The new fixture, adapter and integration directories also carry byte-preserving
attributes. A default Windows checkout with automatic newline conversion has
not been validated against these seals.

```powershell
. rust/llvm-fixtures/dev-env.ps1
$env:PYO3_PYTHON = "$PWD/target/solver-native/venv/Scripts/python.exe"
$auditPython = $env:PYO3_PYTHON
$auditRun = 'rust/migration-audit-r1-r3/runs/58d713f0c156778b'
& $auditPython rust/migration-audit-r1-r3/verify.py --phase preserve
& $auditPython rust/migration-audit-r1-r3/verify.py --phase workspace-delta --base-run rust/migration-audit-r1-r3/runs/4726368a80deca88
& $auditPython rust/migration-audit-r1-r3/verify.py --phase features
& $auditPython rust/migration-audit-r1-r3/verify.py --phase retained
# Expected exit 1 only after all 91 adapters finish: 168 old MOV expectations differ.
& ../Triton/.venv/Scripts/python.exe rust/migration-audit-r1-r3/current_upstream.py --run $auditRun
& ../Triton/.venv/Scripts/python.exe rust/migration-audit-r1-r3/current_arm_forms.py --run $auditRun
& $auditPython rust/migration-audit-r1-r3/resume_affected_gates.py --run-id 58d713f0c156778b --retain-forms-mov-delta
& $auditPython rust/migration-audit-r1-r3/resolve_current_target.py
& $auditPython rust/migration-audit-r1-r3/summarize.py
```

The initial complete workspace receipt and final DOT delta are retained in
separate source-hash run folders; `--phase workspace` runs the full suite again
when required. The source-chain command above checks the exact permitted delta.
The short-cache gate runner supports both fresh and resumed execution and
preserves the failed forms gate without accepting unrelated failures. Its flag
retains that evidence; acceptance still requires independent current-native
proof. Failed attempts and successful verifier versions are archived;
historical milestone receipts are not overwritten.

Compatibility remains Windows x64 MSVC. DOT intentionally maps process-local
addresses while preserving graph identity, and follows the characterized MSVC
map order for conflicting metadata; its helper has quadratic large-slice cost.
The sole isolated Z3 FFI setter selects native printing for the shared backend
context. Native dangling owners and arbitrary invalid UTF-8 retain their
existing boundaries. R04 and R06–R15, other platforms, packaging and
whole-library migration remain separate work.
