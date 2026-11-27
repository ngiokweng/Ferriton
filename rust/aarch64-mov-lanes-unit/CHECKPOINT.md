# Current AArch64 MOV lane regression (R01)

The requested current-sibling MOV correction is implemented in the binding-free
ARM Context. A selected destination element now reads the source first, then
reads the old destination parent and combines unchanged high/low lanes with the
source element. Both symbolic dependencies survive later variable updates.
Partial writes union source/destination taint; whole-vector moves still assign
taint. Overlapping registers and GPR insertion/extraction preserve native values.

The source boundary is explicit: the old pinned oracle and historical recordings
remain unchanged. New evidence targets the separately fingerprinted current
sibling Triton build, its `aarch64Semantics.cpp` and unchanged
`test_aarch64_operands.py`. Its eight original unittest methods pass. The new
native recorder executes all 3,164 inputs twice with identical observations;
rust-anything records those plus generated validation inputs for 3,375 cases.

[Diff](diff.json) is 3,375/3,375; [gate](gate.json) is 14/14; all four
[shadow modes](shadows.json) have zero mismatches. The public Rust regression
tests independently compute lane values and check symbolic reassignment, taint,
overlap, whole-vector assignment and destination-read failure ordering. The
scenario corpus covers ten lane forms, same-register overlap, GPR insertion,
extraction, whole-vector moves and twelve extended ADD forms through six public
owner/scoped instruction/block callers. Exact AST text, evaluation, widths,
effects, metadata, concrete registers and taint are compared.

The [benchmark](bench.json) records native and Rust times including scenario
construction, observation, JSON and the bridge. It is a scenario measurement,
not an application speed claim. No source activation, new registry dependency,
expected-output edit, known difference or tolerance was introduced.

Reproduce with the current sibling's Python runtime:

```powershell
& ..\Triton\.venv\Scripts\python.exe rust/aarch64-mov-lanes-unit/verify.py
```

[Immutable native seal](../aarch64-mov-lanes-fixtures/native-recording-seal.json)
and [original tests](../aarch64-mov-lanes-fixtures/original-tests.json) retain
the exact source/runtime provenance. Joint retained/workspace/feature results
are recorded by the passing [joint acceptance](../migration-audit-r1-r3/validation.json)
and [integration checkpoint](../migration-audit-r1-r3/CHECKPOINT.md). The joint
proof keeps 168 historical MOV expectations intact and independently re-records
their changed current-native results, rather than relabeling the old replay passed.
Compatibility remains Windows x64 MSVC with the existing decoder and ownership
boundaries; R01 does not complete the remaining migration audit items.
