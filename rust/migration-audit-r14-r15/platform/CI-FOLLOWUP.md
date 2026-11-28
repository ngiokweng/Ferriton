# CI failure follow-up (2026-11-28)

The first Rust SDK workflow run, `46120885713`, tested revision
`aace29a66e5335b8b51c7d4b6a5a8c9551ff50b4`. Five Windows/Linux jobs failed;
both macOS jobs were cancelled. The downloaded artifact logs match their
receipts' SHA256 values. The failures were independent:

- Windows reached the standalone LLVM build-script fixture, but Git Bash put
  Git's `link.exe` ahead of MSVC. The job now uses the runner's default shell.
  A local negative check reproduces the same `/usr/bin/link` failure; the native
  developer-shell check executes all twelve fixture cases successfully.
- Linux passed check and Clippy, then failed the retained AArch64 corpus at
  case 104. Capstone 5.0.7's signed printer compares an `int64_t` to C `LONG_MIN`.
  For a MOV immediate of -2^31, MSVC's 32-bit long produces the recorded spelling
  `#-0xffffffff80000000`, while Unix's 64-bit long produces `#-0x80000000`.
  Rust now preserves the recorded spelling on both hosts. Operand values,
  instruction IDs and the vendored Capstone sources are unchanged.

The new regression checks six W/X MOV encodings, their numeric operands and
both JSON and typed-header output. A separate unit test supplies both printer
spellings and checks neighboring values and register-only instructions.

The first repair push, `444df54`, triggered run `46127043759`. Its macOS jobs
were cancelled before receiving a runner, with the annotation
`The configuration 'macos-14-arm64-us-default' is not supported`.
GitHub retired all macOS 14 Actions images on November 2, 2026; see the
[official retirement notice](https://github.com/actions/runner-images/issues/13518).
The matrix now pins the supported `macos-15` image for both Rust toolchains.
This changes the runner image without removing a platform or a check.

Run `46127156045` at `1b4cabd` passed all six Windows/Linux/macOS SDK jobs.
Its Linux backend job passed the default, LLVM, Bitwuzla and Bitwuzla/LLVM
configurations, then failed Z3 shared-variable simplification with
`Z3ToTriton::visit(): 'SymVar_0' AST node not supported yet`.
`z3-sys` probes system pkg-config before emitting the explicit SDK search path;
Ubuntu's Z3 can therefore win linking despite bindings generated from the
pinned 4.13.3 headers. The Linux bootstrap now sets `Z3_NO_PKG_CONFIG=1` so
the explicit SDK path controls linking as well as the existing runtime path.
The converter, dependency versions and regression expectations are unchanged.

Current-source Windows verification receipts live under `target/ci-repair`:

- `acceptance.json`: the joined local acceptance passes, with source and
  artifact fingerprints. Its scope is local Windows verification.
- `workspace/acceptance.json`: fmt, all-target check/Clippy, 1,450 tests and
  Debug/Release builds pass.
- `msrv/validation.json`: Rust 1.97.0 passes all eleven platform commands,
  including 714 production tests, the twelve build-script cases and a default
  thirteen-core SDK installed and executed outside the checkout.
- `stable-matrix/validation.json`: all 46 commands pass across the eight
  Z3/Bitwuzla/LLVM combinations. Each configuration passes check, Clippy,
  714–733 production tests, Release and the execution example. The isolated
  all-feature SDK installation also passes and actually executes all three
  native backends; see `stable-matrix/sdk-installation.json`.
- `aarch64/diff.json`: all 201 unchanged recordings match. The public CPU
  consumer also replays all 201 AArch64 and 802 ARM32 scenarios.
- `aarch64/aarch64-reviewed.json`: the established native-source accounting
  review passes all fourteen gate checks. The unmodified stock 5.0.1 gate
  receipt remains at `aarch64/gate-strict.json`: its only failure counts the
  129-line Python observer instead of the already inventoried 2,897-line native
  implementation. Rust contains 1,554 nonempty implementation lines; the same
  3x + 50 size threshold is retained. All other strict checks pass, including
  eleven unit tests and the preserved test/assertion floor.
- `aarch64-py314/shadows.json`: default, old, shadow and new each match all 201
  recordings, with zero shadow mismatches. The native reference was rebuilt
  from the unchanged `0ff0315021c416995e169334b25eb84f818caaeb` source and pinned
  Capstone library for the corpus's Python 3.14.6 runtime. The private Python
  installation and native build are confined to `target/ci-repair`; neither
  the system Python nor an existing oracle was replaced.
- `aarch64-py314/bench.json`: the recorded workload measures 1.049 ms native
  versus 0.687 ms Rust per scenario, including observation transport,
  approximately 1.53x. This is a single-host fixture measurement.

The earlier Python 3.12 shadow attempt is preserved at `aarch64/shadows.json`.
It exposes two different odd-length `bytes.fromhex` error messages in case
200. Matching the recorded runtime resolves that difference without changing
the port, a recording, an error expectation or a test.

The six new MOV encodings also match the rebuilt native module field for field;
see `aarch64-py314/mov-regressions.json`. The historical preservation check
covers 4,914 unchanged files, including Cargo.lock. Existing JSON/JSONL receipts
and recordings were not rewritten.

Minimum-toolchain and backend-matrix checks use the existing platform runner:

```powershell
. .\rust\migration-audit-r11-r13\environment\dev-env.ps1 -Llvm
rustup run 1.97.0 python rust/migration-audit-r14-r15/platform/check.py --out target/ci-repair/msrv --offline
python rust/migration-audit-r14-r15/platform/check.py --out target/ci-repair/stable-matrix --matrix --offline
```

These local receipts record the pre-push checkpoint. Consult GitHub Actions
for Windows/Linux/macOS runner acceptance of the repair revision. The previous
milestone JSON receipts remain historical and are not represented as validation
of this source change.
