# Migration audit R04–R10

This authorized wave implements and verifies the remaining requested interfaces
and defined behavior. R05 remains complete under ADR-143. The source-bound
[validation receipt](validation.json) records the final counts, gates, timings,
workspace/backend checks and source/artifact hashes.

Final independent replay covers **96 adapters / 395,820 case replays**:
385,516 retained targets and 10,304 new cases. The new module counts are
426 AST, 1,062 decoder, 101 lifetime, 531 container and 8,184 metadata cases.
The 20 affected historical adapters pass **244 gate checks**, covering 38,188
recorded cases. Complete workspace fmt/check/Clippy, **1,423 tests**, and
Debug/Release builds pass. All eight LLVM/Z3/Bitwuzla combinations and the
enabled public Solver converter tests pass with identical source pins. Final
acceptance and historical/dependency preservation are sealed in the
`passed=true` validation receipt. Claim
`codex-migration-audit-r4-r10-2026-11-27` is closed; no next module is claimed.

| Audit item | Delivered behavior | Module evidence |
| --- | --- | --- |
| R04 | Public parents, ancestor traversal, cached width setter, explicit collect and actual mutable children storage; safe cleanup when breaking raw child cycles | [AST checkpoint](../ast-lowlevel-unit/CHECKPOINT.md) |
| R06 | Actual Capstone 5.0.7 source with unchanged binding versions; fixed AArch64 overlong input's decoded-byte snapshot; complete Thumb16 and additional arbitrary buffers | [Decoder checkpoint](../decoder-alignment/CHECKPOINT.md) |
| R07–R08 | Native exceptional callback exits and populated mixed-architecture array assignment; independent destructor/capture/donor ownership probes and safe Rust tests | [Lifetime checkpoint](../lifetime-audit-unit/CHECKPOINT.md) |
| R09 | Typed replace/insert/erase-range/resize with native destination-slot rules, plus local-address ordered effect iteration | [Container checkpoint](../value-container-unit/CHECKPOINT.md) |
| R10 | Lossless arbitrary metadata bytes across storage, hashing, copy, alias lookup, AST/converter symbols, callback allocation and byte printers/lifters | [Metadata checkpoint](../metadata-bytes-unit/CHECKPOINT.md) |

Existing UTF-8 APIs remain available. New byte APIs preserve embedded NUL and
invalid UTF-8. Borrowed text views provide a documented replacement view;
fallible String renderers report invalid UTF-8 explicitly. Byte renderers retain
the exact native stream. The user approved this interface direction.

R07/R08 retain measured differences: native capture destruction can occur during
the callback; Rust retains it through return. Native displaced engines can leak
beyond Context destruction; Rust releases retired owners at Context drop. Rust
retains donor owners and returns a borrow error on conflicting access. These are
tested ownership policies, not universal raw-pointer lifetime equivalence.
R09 preserves explicit raw Vec/reallocation, uninitialized native Thumb and
cross-process pointer-order boundaries. [Contracts](CONTRACTS.md) distinguishes
actual differences, source-proven undefined behavior and supported typed APIs.

The 91 historical adapters are rebuilt and independently replayed against their
original native pin and Rust. Historical expectations remain unchanged. The 168
MOV cases previously authorized under R01 are separately checked against repeated
current-native results; the original false replay/conflict receipts remain intact.
New module cases are independently replayed against both implementations as well.
No expected result, tolerance, known difference or test floor is weakened.

Three short Python loaders observe substantive C++ implementations. Their audited
source-aware gates use fingerprinted native sources with the unchanged 3x+50
budget; strict v5 size-only failure receipts retain their other successful checks.
Other new gates use strict v5 directly. Historical affected gates run in isolated
copies with existing test floors, byte-matched source mirrors and native-source
size accounting; original manifests, recordings and gate receipts remain intact.

The AST low-level scenario benchmark is approximately one-third slower than its
native observer in the measured fixture. Other module timings are retained in
the validation receipt. These benchmarks include construction, JSON and bridge
costs; none establishes application-wide performance or activates a replacement.

The intentional dependency change is `capstone-sys` 0.18.0 from the registry to
verified local bindings plus upstream Capstone 5.0.7. All previous package versions
remain unchanged, and every other original source/checksum stays pinned. Exact
source archives preserve modified historical production/observer files separately
from immutable native recordings and prior receipts.

Reproduce from the repository root after dot-sourcing `rust/llvm-fixtures/dev-env.ps1`:

```powershell
$python = 'rust/context-lea-planning/native-build/venv/Scripts/python.exe'
& $python rust/migration-audit-r4-r10/verify.py --phase preserve
& $python rust/migration-audit-r4-r10/verify.py --phase native
cargo build --workspace --locked --offline
& $python rust/migration-audit-r4-r10/verify.py --phase rust
& $python rust/migration-audit-r4-r10/verify.py --phase current
& $python rust/migration-audit-r4-r10/verify.py --phase new
& $python rust/migration-audit-r4-r10/check_workspace.py --phase workspace
& $python rust/migration-audit-r4-r10/check_workspace.py --phase features
& $python rust/migration-audit-r4-r10/finalize.py
```

The individual checkpoints retain their module verifier commands; affected-gate
reproduction is in `verify_affected.py`. Run replay phases before further
Cargo builds so their DLL identity remains fixed. Final acceptance stays Windows
x64 MSVC with existing native SDKs. R11–R15, new platforms and whole-library
cutover remain outside this wave. No next module is started.
