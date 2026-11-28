# Isolated libc workload profiling

`libc-profile-snapshot.json` seals the accepted source SDK ZIP, its SHA256,
the copied libc/AST adapter sources and the exact files changed only inside
that extracted `target/` snapshot. It does not claim that its compiled adapter
source is the current checkout. The libc adapter was copied before this profile
and includes its hash in the receipt. Production and historical source/oracle
files were not edited by the profiler.

Reproduce on the Windows build host after the SDK ZIP is available:

```powershell
python rust\migration-audit-r11-r13\r12-continued\libc-profile-setup.py
. .\rust\migration-audit-r11-r13\environment\dev-env.ps1
python rust\migration-audit-r11-r13\r12-continued\libc-profile-run.py --profile instrumented --build-only
python rust\migration-audit-r11-r13\r12-continued\libc-profile-run.py --profile instrumented --skip-build
```

The driver compares all 592 recorded outputs before each timing run and aborts
on any mismatch. `--profile instrumented` is optimized code with debug info and
25 timing scopes in the copied snapshot; production behavior does not change.
The receipt's `compiled_source_sha256` identifies every exact compiled file.
Scope time is inclusive and nested, so stage totals must not be added or
normalized into shares. Harness samples are approximately 5.60–5.69 seconds
per 592-case replay without the Python binding/JSON bridge.

Observed totals across three full workload passes:

| Stage | Time | Calls |
| --- | ---: | ---: |
| ARM64 decode | 5.220 s | 151,455 |
| Instruction semantics | 5.576 s | 151,455 |
| AST initialization | 2.711 s | 3,670,170 |
| Typed operand construction | 2.621 s | 249,846 |
| Guest libc image load and memory sync | 1.788 s | 1,143 |
| Capstone disassembly | 0.861 s | 151,455 |
| Register object JSON | 0.563 s | 400,428 |
| Register-name linear lookup | 0.209 s | 1,444,752 |
| Image/guest memory reads | 0.166 s | 1,143 |
| Final adapter output JSON | 0.016 s | 1,143 |

Creating a Capstone handle per instruction costs 0.030 s total for the full
three-pass corpus; it is not the primary issue. Final JSON serialization is
also negligible in this typed core caller. The strongest scoped follow-ups
from this run are decode/semantics and initialization/operand work, followed
by full-image writes plus symbolic-memory synchronization. The data establishes
candidate hotspots and characterization; it does not establish a production
speedup. R11's later AST edits are not in this sealed snapshot.

## Split image-load profile (v3)

The v3 profiler adds four scopes inside the sealed SDK snapshot to separate CPU memory writes, the initial BTreeMap collection, symbolic-memory synchronization, and its erase loop. Its receipt is `libc-profile-image-v3.json`; the 478-file source manifest and executable SHA256 are recorded there. The profiler snapshot came from the accepted SDK archive `d8313ab29d2872b551afa9cca8a0967394e6e07b63f53c4d6b3032a2720cfe43`, so it predates later working-tree R12 changes and is diagnostic only. The profiled `arm-context-core/src/lib.rs`, including instrumentation, has SHA256 `dc53e5009172035c462be3a0deff2357a98191e2d2876859cbb05b3402866d68`.

All 592 libc cases passed on each of three replays; the 426-case AST corpus also passed on each replay. The instrumented libc wall samples were 6.329, 6.013, and 5.798 seconds. Across the three libc passes, image load measured 1.934 s (1,143 calls), CPU writes 0.905 s (5,715), initial BTreeMap collection 0.847 s (1,143), symbolic sync 1.098 s (5,715), and the erase loop 1.097 s (5,715). These scopes overlap: the erase loop is inside symbolic sync, so stage times must not be added or treated as percentages. This second instrumentation changes harness overhead; its wall samples are not directly comparable with the earlier 25-scope run or production performance.

The failed v2 build logs remain in `libc-profile-image-build.{txt,jsonl}`. The corrected v3 setup, runner, snapshot receipt, build-attempt log, and measured receipt are kept separately; no production source was changed by profiling.
